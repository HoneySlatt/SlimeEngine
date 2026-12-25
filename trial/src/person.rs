//! A body of fourteen jointed parts that follows a clip, is struck, falls and rises. The clip is
//! made in code: a walk on the spot.

use std::f32::consts::TAU;

use glam::{DVec3, Quat, Vec3};

use crate::phys::{Desc, Hold, Id, Phys};

struct Part {
    parent: usize,
    /// Where it is joined, seen from its parent's middle and from its own.
    at_parent: Vec3,
    at_own: Vec3,
    half: f32,
    radius: f32,
    mass: f32,
}

const fn part(parent: usize, at_parent: [f32; 3], up: f32, half: f32, radius: f32, mass: f32) -> Part {
    Part { parent, at_parent: Vec3::from_array(at_parent), at_own: Vec3::new(0.0, up, 0.0), half, radius, mass }
}

/// Pelvis, belly, chest, head; then for each side an arm in two parts and a leg in three.
const PARTS: [Part; 14] = [
    part(0, [0.0, 0.0, 0.0], 0.0, 0.05, 0.12, 12.0),
    part(0, [0.0, 0.10, 0.0], -0.10, 0.05, 0.11, 10.0),
    part(1, [0.0, 0.10, 0.0], -0.14, 0.08, 0.13, 16.0),
    part(2, [0.0, 0.20, 0.0], -0.14, 0.03, 0.09, 5.0),
    part(2, [-0.21, 0.10, 0.0], 0.14, 0.10, 0.045, 2.2),
    part(4, [0.0, -0.14, 0.0], 0.13, 0.10, 0.04, 1.6),
    part(2, [0.21, 0.10, 0.0], 0.14, 0.10, 0.045, 2.2),
    part(6, [0.0, -0.14, 0.0], 0.13, 0.10, 0.04, 1.6),
    part(0, [-0.10, -0.08, 0.0], 0.21, 0.14, 0.065, 8.0),
    part(8, [0.0, -0.21, 0.0], 0.20, 0.14, 0.05, 4.0),
    part(9, [0.0, -0.20, 0.0], 0.04, 0.05, 0.035, 1.2),
    part(0, [0.10, -0.08, 0.0], 0.21, 0.14, 0.065, 8.0),
    part(11, [0.0, -0.21, 0.0], 0.20, 0.14, 0.05, 4.0),
    part(12, [0.0, -0.20, 0.0], 0.04, 0.05, 0.035, 1.2),
];
pub const COUNT: usize = PARTS.len();
/// The parts held to the clip from outside, as games do: the pelvis and the chest.
const HELD: [usize; 2] = [0, 2];
/// The pelvis above the floor, one foot just clear of it.
const HEIGHT: f64 = 1.0;

pub type Pose = [(DVec3, Quat); COUNT];

/// The angles of the clip at a time: each part turned within its parent.
fn turns(t: f32) -> [Quat; COUNT] {
    let phase = t * TAU;
    let mut q = [Quat::IDENTITY; COUNT];
    let x = Quat::from_rotation_x;
    q[1] = Quat::from_rotation_y(0.08 * phase.sin());
    q[2] = Quat::from_rotation_y(-0.16 * phase.sin()) * x(0.05);
    q[3] = Quat::from_rotation_y(0.08 * phase.sin());
    for (arm, leg, side) in [(4, 8, 1.0f32), (6, 11, -1.0)] {
        let swing = side * phase.sin();
        q[arm] = x(0.35 * swing) * Quat::from_rotation_z(-0.12 * side);
        q[arm + 1] = x(-0.5 - 0.15 * swing);
        q[leg] = x(-0.45 * swing);
        let bend = 0.5 + 0.45 * (phase + side * 1.2).cos();
        q[leg + 1] = x(bend);
        // The foot stays level.
        q[leg + 2] = x(0.45 * swing - bend) * Quat::from_rotation_x(TAU / 4.0);
    }
    q
}

/// Where the clip places each part, the pelvis over `root`.
pub fn clip(root: DVec3, t: f32) -> Pose {
    let turns = turns(t);
    let bob = 0.015 * f64::from((2.0 * t * TAU).cos());
    let mut pose = [(DVec3::ZERO, Quat::IDENTITY); COUNT];
    pose[0] = (root + DVec3::Y * (HEIGHT + bob), turns[0]);
    for n in 1..COUNT {
        let (at, turn) = pose[PARTS[n].parent];
        let q = turn * turns[n];
        pose[n] = (at + (turn * PARTS[n].at_parent - q * PARTS[n].at_own).as_dvec3(), q);
    }
    pose
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Follows,
    /// Struck at a step: limp, nothing holds its pelvis.
    Falls { since: u64 },
    /// Rises since a step, its pelvis brought from there to the clip.
    Rises { since: u64, from: [(DVec3, Quat); 2] },
}

#[derive(Clone)]
pub struct Person {
    pub root: DVec3,
    pub parts: Vec<Id>,
    joints: Vec<u32>,
    /// What leads the parts of [`HELD`], and the joints that hold them to it.
    anchors: [Id; 2],
    held: [u32; 2],
    /// By how much each joint's frequency is raised: see [`burdens`].
    burdens: ([f32; COUNT], [f32; 2]),
    pub mood: Mood,
    pub struck_at: Option<u64>,
    pub rose_at: Option<u64>,
}

/// Both libraries size a motor by the inertia of the two parts that it joins, where a hip carries a
/// whole leg: about forty times more. Each frequency is raised so that the chain below the joint
/// answers at the one asked.
fn burdens() -> ([f32; COUNT], [f32; 2]) {
    let pose = clip(DVec3::ZERO, 0.0);
    // Across its length, as a rod.
    let own = |n: usize| PARTS[n].mass * (2.0 * (PARTS[n].half + PARTS[n].radius)).powi(2) / 12.0;
    let below = |n: usize, m: usize| {
        let mut at = m;
        while at > n {
            at = PARTS[at].parent;
        }
        at == n
    };
    let chain = |n: usize, except: usize| -> f32 {
        let joint = pose[n].0 + (pose[n].1 * PARTS[n].at_own).as_dvec3();
        let parts = (n..COUNT).filter(|&m| below(n, m) && !below(except, m));
        parts.map(|m| own(m) + PARTS[m].mass * (pose[m].0 - joint).length_squared() as f32).sum()
    };
    let joints = std::array::from_fn(|n| {
        if n == 0 { 1.0 } else { (chain(n, COUNT) * (1.0 / own(n) + 1.0 / own(PARTS[n].parent))).sqrt() }
    });
    // The pelvis carries what the chest does not.
    (joints, [(chain(HELD[0], HELD[1]) / own(HELD[0])).sqrt(), (chain(HELD[1], COUNT) / own(HELD[1])).sqrt()])
}

const LIMBS: Hold = Hold { hz: 9.0, damping: 1.0, force: 0.0, torque: 400.0 };
const ROOT: Hold = Hold { hz: 2.0, damping: 1.0, force: 1_000.0, torque: 600.0 };
const LIMP_LIMBS: Hold = Hold { hz: 1.0, damping: 1.0, force: 0.0, torque: 15.0 };

impl Person {
    pub fn new<P: Phys>(world: &mut P, root: DVec3, team: u32) -> Self {
        let pose = clip(root, 0.0);
        let anchors = HELD.map(|part| {
            let anchor = world.add(&Desc { team, ..Desc::led(root + DVec3::Y * 20.0) }, &P::ball(0.01));
            world.set_pose(anchor, pose[part].0, pose[part].1);
            anchor
        });
        let parts: Vec<Id> = PARTS
            .iter()
            .zip(&pose)
            .map(|(part, &(p, q))| {
                let desc = Desc { q, team, friction: 0.8, ..Desc::loose(p, part.mass) };
                world.add(&desc, &P::capsule(part.half, part.radius))
            })
            .collect();
        // At the clip's own speeds.
        let soon = clip(root, 1.0e-3);
        for ((&id, now), soon) in parts.iter().zip(&pose).zip(&soon) {
            let lin = ((soon.0 - now.0) / 1.0e-3).as_vec3();
            world.set_velocity(id, lin, (soon.1 * now.1.inverse()).to_scaled_axis() / 1.0e-3);
        }
        let joints = (1..COUNT).map(|n| world.joint(parts[PARTS[n].parent], parts[n], PARTS[n].at_parent, PARTS[n].at_own, false)).collect();
        let held = [0, 1].map(|n| world.joint(anchors[n], parts[HELD[n]], Vec3::ZERO, Vec3::ZERO, true));
        Self { root, parts, joints, anchors, held, burdens: burdens(), mood: Mood::Follows, struck_at: None, rose_at: None }
    }

    /// Before the world's step: the clip of the step's end becomes the joints' targets.
    pub fn before<P: Phys>(&mut self, world: &mut P, step: u64, dt: f32) {
        // Struck when a part stands too far from the clip, or its trunk leaves it too fast; not in the half
        // second after it has started, or stood up.
        if self.mood == Mood::Follows && step > self.rose_at.map_or(0, |rose| rose + 60) + 30 && (self.worst(world, step, dt).0 > 0.12 || self.hurried(world, step, dt) > 0.5) {
            self.mood = Mood::Falls { since: step };
            self.struck_at.get_or_insert(step);
        }
        if let Mood::Falls { since } = self.mood
            && step >= since + 90
        {
            let from = HELD.map(|part| {
                let b = world.get(self.parts[part]).expect("a part");
                (b.p, b.q)
            });
            self.mood = Mood::Rises { since: step, from };
            self.root = DVec3::new(from[0].0.x, self.root.y, from[0].0.z);
            self.rose_at.get_or_insert(step);
        }
        let (now, next) = (step as f32 * dt, (step + 1) as f32 * dt);
        let pose = clip(self.root, next);
        let target = HELD.map(|part| pose[part]);
        let (limbs, root, lead) = match self.mood {
            Mood::Follows => (LIMBS, ROOT, target),
            Mood::Falls { .. } => (LIMP_LIMBS, crate::car::LIMP, target),
            Mood::Rises { since, from } => {
                // A second to stand: pelvis and chest along a smooth way, the limbs firmer and firmer.
                let u = ((step + 1 - since) as f32 * dt).min(1.0);
                let s = u * u * (3.0 - 2.0 * u);
                if u >= 1.0 {
                    self.mood = Mood::Follows;
                }
                let limbs = Hold { hz: 1.0 + 8.0 * s, torque: 60.0 + 340.0 * s, ..LIMBS };
                (limbs, ROOT, [0, 1].map(|n| (from[n].0.lerp(target[n].0, f64::from(s)), from[n].1.slerp(target[n].1, s))))
            }
        };
        for n in 0..2 {
            world.lead(self.anchors[n], lead[n].0, lead[n].1, dt);
            let hold = Hold { hz: root.hz * self.burdens.1[n], ..root };
            world.joint_lead(self.held[n], Quat::IDENTITY, Vec3::ZERO, hold);
        }
        let (a, b) = (turns(now), turns(next));
        for n in 1..COUNT {
            let spin = (a[n].inverse() * b[n]).to_scaled_axis() / dt;
            let limbs = Hold { hz: limbs.hz * self.burdens.0[n], ..limbs };
            world.joint_lead(self.joints[n - 1], a[n].slerp(b[n], P::LEAD), spin, limbs);
        }
    }

    /// The farthest part from the clip at a step, in metres, and the most turned, in degrees.
    pub fn worst<P: Phys>(&self, world: &P, step: u64, dt: f32) -> (f64, f64) {
        let pose = clip(self.root, step as f32 * dt);
        let mut worst = (0.0f64, 0.0f64);
        for (&id, (p, q)) in self.parts.iter().zip(pose) {
            let b = world.get(id).expect("a part");
            worst.0 = worst.0.max((b.p - p).length());
            worst.1 = worst.1.max(f64::from(b.q.normalize().angle_between(q)).to_degrees());
        }
        worst
    }

    /// The greatest speed of a held part against the clip's own.
    fn hurried<P: Phys>(&self, world: &P, step: u64, dt: f32) -> f32 {
        let (now, soon) = (clip(self.root, step as f32 * dt), clip(self.root, (step + 1) as f32 * dt));
        let off = |part: usize| (world.get(self.parts[part]).expect("a part").lin - ((soon[part].0 - now[part].0) / f64::from(dt)).as_vec3()).length();
        HELD.map(off).into_iter().fold(0.0, f32::max)
    }

    /// How far the worst joint is open.
    pub fn open<P: Phys>(&self, world: &P) -> f64 {
        (1..COUNT)
            .map(|n| {
                let (a, b) = (world.get(self.parts[PARTS[n].parent]).unwrap(), world.get(self.parts[n]).unwrap());
                let (a, b) = (a.p + (a.q * PARTS[n].at_parent).as_dvec3(), b.p + (b.q * PARTS[n].at_own).as_dvec3());
                (a - b).length()
            })
            .fold(0.0, f64::max)
    }
}
