// Rapier behind the trial's interface; included twice, in single and in double precision.
use glam::{DVec3, Quat, Vec3};
use rapier::control::{CharacterLength, KinematicCharacterController};
use rapier::prelude::*;

use crate::phys::{Body, Desc, Hit, Hold, Id, Kind, Phys};

pub struct World {
    pub w: PhysicsWorld,
    ids: Vec<Option<(RigidBodyHandle, ColliderHandle)>>,
    joints: Vec<ImpulseJointHandle>,
    /// Whether a restore makes a new pipeline, whose buffers know nothing of the steps undone.
    pub fresh: bool,
    threads: usize,
}

/// What a copy holds: all of `PhysicsWorld` but its pipelines, which are workspace.
#[derive(Clone)]
pub struct Copy {
    gravity: Vector,
    parameters: IntegrationParameters,
    islands: IslandManager,
    broad_phase: BroadPhaseBvh,
    narrow_phase: NarrowPhase,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    impulse_joints: ImpulseJointSet,
    multibody_joints: MultibodyJointSet,
    ccd: CCDSolver,
    ids: Vec<Option<(RigidBodyHandle, ColliderHandle)>>,
    joints: Vec<ImpulseJointHandle>,
}

pub struct Walker {
    p: DVec3,
    shape: Capsule,
    fall: Real,
    /// What it stands on, and where that stood at the last step.
    ground: Option<(RigidBodyHandle, Pose)>,
}

fn v(a: Vec3) -> Vector {
    Vector::new(a.x as Real, a.y as Real, a.z as Real)
}
fn vd(a: DVec3) -> Vector {
    Vector::new(a.x as Real, a.y as Real, a.z as Real)
}
fn rot(q: Quat) -> Rotation {
    Rotation::from_xyzw(q.x as Real, q.y as Real, q.z as Real, q.w as Real)
}
fn back(a: Vector) -> Vec3 {
    Vec3::new(a.x as f32, a.y as f32, a.z as f32)
}
fn backd(a: Vector) -> DVec3 {
    DVec3::new(f64::from(a.x), f64::from(a.y), f64::from(a.z))
}
fn body_type(kind: Kind) -> RigidBodyType {
    match kind {
        Kind::Fixed => RigidBodyType::Fixed,
        Kind::Led => RigidBodyType::KinematicPositionBased,
        Kind::Loose => RigidBodyType::Dynamic,
    }
}

impl World {
    fn body(&self, id: Id) -> Option<&RigidBody> {
        let (body, _) = (*self.ids.get(id as usize)?)?;
        self.w.bodies.get(body)
    }
    fn body_mut(&mut self, id: Id) -> &mut RigidBody {
        let (body, _) = self.ids[id as usize].expect("alive");
        self.w.bodies.get_mut(body).expect("alive")
    }
    fn pool(&mut self) {
        #[cfg(feature = "threads")]
        self.w.set_thread_pool(Some(crate::pool(self.threads)));
    }
}

impl Phys for World {
    type Shape = SharedShape;
    type Copy = Copy;
    type Walker = Walker;
    const NAME: &'static str = LABEL;
    /// The middle: its solver cuts the step in four and reads the same target at each.
    const LEAD: f32 = 0.5;
    const WALKS_FIRST: bool = false;

    fn ball(r: f32) -> SharedShape {
        SharedShape::ball(r as Real)
    }
    fn boxed(half: Vec3) -> SharedShape {
        SharedShape::cuboid(half.x as Real, half.y as Real, half.z as Real)
    }
    fn capsule(half: f32, r: f32) -> SharedShape {
        SharedShape::capsule_y(half as Real, r as Real)
    }
    fn mesh(vertices: &[Vec3], triangles: &[[u32; 3]]) -> SharedShape {
        SharedShape::trimesh(vertices.iter().map(|&a| v(a)).collect(), triangles.to_vec()).expect("a mesh")
    }

    fn new(_max: u32, threads: usize, gravity: Vec3) -> Self {
        let mut w = PhysicsWorld::new();
        w.gravity = v(gravity);
        // 400 m/s by default, too slow for a ship.
        w.integration_parameters.normalized_max_linear_velocity = 1.0e5;
        let mut world = Self { w, ids: Vec::new(), joints: Vec::new(), fresh: true, threads };
        world.pool();
        world
    }

    fn add(&mut self, d: &Desc, shape: &SharedShape) -> Id {
        let body = RigidBodyBuilder::new(body_type(d.kind))
            .pose(Pose::from_parts(vd(d.p), rot(d.q)))
            .linvel(v(d.lin))
            .angvel(v(d.ang))
            .gravity_scale(d.pull as Real)
            .can_sleep(d.can_sleep)
            .ccd_enabled(d.fast);
        let bit = Group::from_bits_truncate(1 << d.team.min(31));
        let filter = if d.team == 0 { Group::ALL } else { Group::ALL.difference(bit) };
        let collider = ColliderBuilder::new(shape.clone())
            .mass(d.mass as Real)
            .friction(d.friction as Real)
            .restitution(d.restitution as Real)
            .collision_groups(InteractionGroups::new(bit, filter, InteractionTestMode::And));
        let handles = self.w.insert(body, collider);
        self.ids.push(Some(handles));
        self.ids.len() as Id - 1
    }
    fn remove(&mut self, id: Id) {
        let (body, _) = self.ids[id as usize].take().expect("alive");
        self.w.remove_body(body);
    }
    fn settle(&mut self) {
        // `detect_collisions` takes the news of a body added without telling the solver of it: one
        // that moves would then stay where it is for good. Only the ground is told ahead.
        if self.w.bodies.iter().all(|(_, b)| b.is_fixed()) {
            self.w.detect_collisions(&(), &());
        }
    }
    fn step(&mut self, dt: f32) {
        // The step divided as the engine would, not from an `f32` rounded once.
        self.w.integration_parameters.dt = dt as Real;
        self.w.step();
    }
    fn given(&self) -> u32 {
        self.ids.len() as u32
    }
    fn get(&self, id: Id) -> Option<Body> {
        let b = self.body(id)?;
        let q = b.rotation();
        Some(Body {
            p: backd(b.translation()),
            q: Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32),
            lin: back(b.linvel()),
            ang: back(b.angvel()),
            awake: !b.is_fixed() && !b.is_sleeping(),
        })
    }
    fn set_pose(&mut self, id: Id, p: DVec3, q: Quat) {
        self.body_mut(id).set_position(Pose::from_parts(vd(p), rot(q)), true);
    }
    fn set_velocity(&mut self, id: Id, lin: Vec3, ang: Vec3) {
        let b = self.body_mut(id);
        b.set_linvel(v(lin), true);
        b.set_angvel(v(ang), true);
    }
    fn lead(&mut self, id: Id, p: DVec3, q: Quat, _dt: f32) {
        self.body_mut(id).set_next_kinematic_position(Pose::from_parts(vd(p), rot(q)));
    }
    fn set_kind(&mut self, id: Id, kind: Kind) {
        self.body_mut(id).set_body_type(body_type(kind), true);
    }
    fn set_pull(&mut self, id: Id, pull: f32) {
        self.body_mut(id).set_gravity_scale(pull as Real, true);
    }
    fn push(&mut self, id: Id, force: Vec3, torque: Vec3) {
        // Rapier keeps a force until told otherwise.
        let b = self.body_mut(id);
        b.reset_forces(true);
        b.reset_torques(true);
        b.add_force(v(force), true);
        b.add_torque(v(torque), true);
    }
    fn ray(&self, from: DVec3, to: Vec3, skip: Id, fixed_only: bool) -> Option<Hit> {
        let mut filter = if fixed_only { QueryFilter::only_fixed() } else { QueryFilter::default() };
        if let Some(Some((body, _))) = self.ids.get(skip as usize) {
            filter = filter.exclude_rigid_body(*body);
        }
        let ray = Ray::new(vd(from), v(to));
        let (_, hit) = self.w.query_pipeline_with_filter(filter).cast_ray_and_get_normal(&ray, 1.0, true)?;
        Some(Hit { fraction: hit.time_of_impact as f32, normal: back(hit.normal) })
    }

    fn joint(&mut self, a: Id, b: Id, at_a: Vec3, at_b: Vec3, soft: bool) -> u32 {
        let locked = if soft { JointAxesMask::empty() } else { JointAxesMask::LIN_AXES };
        let joint = GenericJointBuilder::new(locked).local_anchor1(v(at_a)).local_anchor2(v(at_b)).contacts_enabled(false);
        let (a, b) = (self.ids[a as usize].expect("alive").0, self.ids[b as usize].expect("alive").0);
        self.joints.push(self.w.insert_impulse_joint(a, b, joint.build()));
        self.joints.len() as u32 - 1
    }
    fn joint_lead(&mut self, joint: u32, q: Quat, spin: Vec3, hold: Hold) {
        let joint = self.w.impulse_joints.get_mut(self.joints[joint as usize], true).expect("a joint");
        let data = &mut joint.data;
        // The target turns the first frame, so that the three motors each bring their angle to 0:
        // Rapier's motors have an angle an axis, not an orientation.
        data.local_frame1.rotation = rot(q);
        let w = std::f32::consts::TAU * hold.hz;
        let (stiffness, damping) = (w * w, 2.0 * hold.damping * w);
        let soft = !data.locked_axes.contains(JointAxesMask::LIN_X);
        let spin = [spin.x, spin.y, spin.z];
        for (n, axis) in [JointAxis::LinX, JointAxis::LinY, JointAxis::LinZ, JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ].into_iter().enumerate() {
            if n < 3 && !soft {
                continue;
            }
            let (target, limit) = if n < 3 { (0.0, hold.force) } else { (spin[n - 3], hold.torque) };
            data.set_motor(axis, 0.0, target as Real, stiffness as Real, damping as Real);
            data.set_motor_max_force(axis, if hold.hz > 0.0 { limit as Real } else { 0.0 });
        }
    }

    fn copy(&self) -> Copy {
        let w = &self.w;
        Copy {
            gravity: w.gravity,
            parameters: w.integration_parameters,
            islands: w.islands.clone(),
            broad_phase: w.broad_phase.clone(),
            narrow_phase: w.narrow_phase.clone(),
            bodies: w.bodies.clone(),
            colliders: w.colliders.clone(),
            impulse_joints: w.impulse_joints.clone(),
            multibody_joints: w.multibody_joints.clone(),
            ccd: w.ccd_solver.clone(),
            ids: self.ids.clone(),
            joints: self.joints.clone(),
        }
    }
    fn copy_into(&self, copy: &mut Copy) {
        // Each set derives `Clone`, whose `clone_from` allocates again.
        *copy = self.copy();
    }
    fn restore(&mut self, copy: &Copy) {
        let c = copy.clone();
        self.w.gravity = c.gravity;
        self.w.integration_parameters = c.parameters;
        self.w.islands = c.islands;
        self.w.broad_phase = c.broad_phase;
        self.w.narrow_phase = c.narrow_phase;
        self.w.bodies = c.bodies;
        self.w.colliders = c.colliders;
        self.w.impulse_joints = c.impulse_joints;
        self.w.multibody_joints = c.multibody_joints;
        self.w.ccd_solver = c.ccd;
        self.ids = c.ids;
        self.joints = c.joints;
        if self.fresh {
            self.w.physics_pipeline = PhysicsPipeline::new();
            self.pool();
        }
    }

    fn walker(&mut self, p: DVec3, half: f32, r: f32) -> Walker {
        Walker { p, shape: Capsule::new_y(half as Real, r as Real), fall: 0.0, ground: None }
    }
    fn walk(&mut self, walker: &mut Walker, walk: Vec3, dt: f32) {
        let dt = dt as Real;
        // Rapier's walker slides off a ground that moves: the trial carries it, by the whole motion
        // of the ground since the last step.
        if let Some((ground, before)) = walker.ground
            && let Some(ground) = self.w.bodies.get(ground)
        {
            let carried = *ground.position() * before.inverse();
            walker.p = backd(carried.transform_point(vd(walker.p)));
        }
        let up = Vector::new(0.0, 1.0, 0.0);
        let controller = KinematicCharacterController {
            snap_to_ground: Some(CharacterLength::Absolute(0.3)),
            offset: CharacterLength::Absolute(0.01),
            ..Default::default()
        };
        walker.fall += self.w.gravity.y * dt;
        let bodies = &self.w.bodies;
        let steady = |_: ColliderHandle, c: &Collider| c.parent().and_then(|b| bodies.get(b)).is_some_and(|b| !b.is_dynamic());
        let filter = QueryFilter { predicate: Some(&steady), ..QueryFilter::default() };
        let mut queries = self.w.query_pipeline_with_filter(filter);
        // The library adds the ground's motion only when a cast has touched it, so not at every
        // step: given no body, it adds none.
        let none = RigidBodySet::new();
        queries.bodies = &none;
        let at = Pose::from_translation(vd(walker.p));
        let wanted = v(walk) * dt + up * walker.fall * dt;
        let moved = controller.move_shape(dt, &queries, &walker.shape, &at, wanted, |_| {});
        if moved.grounded {
            walker.fall = 0.0;
        }
        walker.p += backd(moved.translation);
        let reach = walker.shape.half_height() + walker.shape.radius + 0.4;
        let ray = Ray::new(vd(walker.p), -up);
        let under = queries.cast_ray(&ray, reach, true).and_then(|(c, _)| self.w.colliders[c].parent());
        walker.ground = under.map(|b| (b, *self.w.bodies[b].position()));
    }
    fn walker_at(&self, walker: &Walker) -> DVec3 {
        walker.p
    }
}
