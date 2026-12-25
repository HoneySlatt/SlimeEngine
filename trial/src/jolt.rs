//! Jolt behind the trial's interface, through the C layer of `shim/jolt.cpp`.

use std::ffi::c_int;
use std::sync::Arc;

use glam::{DVec3, Quat, Vec3};

use crate::phys::{Body, Desc, Hit, Hold, Id, Kind, Phys};

#[repr(C)]
struct RawWorld([u8; 0]);
#[repr(C)]
struct RawShape([u8; 0]);
#[repr(C)]
struct RawWalker([u8; 0]);

#[repr(C)]
struct RawDesc {
    position: [f64; 3],
    rotation: [f32; 4],
    linear: [f32; 3],
    angular: [f32; 3],
    mass: f32,
    friction: f32,
    restitution: f32,
    pull: f32,
    linear_damping: f32,
    angular_damping: f32,
    kind: u32,
    team: u32,
    can_sleep: u32,
    fast: u32,
    flat: u32,
}

unsafe extern "C" {
    fn jw_new(max: u32, threads: u32, gravity: *const f32) -> *mut RawWorld;
    fn jw_free(w: *mut RawWorld);
    fn js_ball(r: f32) -> *const RawShape;
    fn js_box(h: *const f32) -> *const RawShape;
    fn js_capsule(half: f32, r: f32) -> *const RawShape;
    fn js_mesh(v: *const f32, nv: u32, t: *const u32, nt: u32) -> *const RawShape;
    fn js_free(s: *const RawShape);
    fn jw_add(w: *mut RawWorld, id: u32, d: *const RawDesc, s: *const RawShape);
    fn jw_remove(w: *mut RawWorld, id: u32);
    fn jw_settle(w: *mut RawWorld);
    fn jw_step(w: *mut RawWorld, dt: f32);
    fn jw_get(w: *const RawWorld, id: u32, p: *mut f64, r: *mut f32) -> c_int;
    fn jw_set_pose(w: *mut RawWorld, id: u32, p: *const f64, q: *const f32);
    fn jw_set_velocity(w: *mut RawWorld, id: u32, l: *const f32, a: *const f32);
    fn jw_lead(w: *mut RawWorld, id: u32, p: *const f64, q: *const f32, dt: f32);
    fn jw_set_kind(w: *mut RawWorld, id: u32, kind: u32);
    fn jw_set_pull(w: *mut RawWorld, id: u32, pull: f32);
    fn jw_push(w: *mut RawWorld, id: u32, f: *const f32, t: *const f32);
    fn jw_ray(w: *const RawWorld, from: *const f64, to: *const f32, skip: u32, fixed_only: u32, hit: *mut f32) -> i64;
    fn jw_cast(w: *const RawWorld, s: *const RawShape, from: *const f64, to: *const f32, skip: u32) -> f32;
    fn jw_joint(w: *mut RawWorld, a: u32, b: u32, at_a: *const f32, at_b: *const f32, soft: u32) -> u32;
    #[allow(clippy::too_many_arguments)]
    fn jw_joint_lead(w: *mut RawWorld, j: u32, q: *const f32, spin: *const f32, hz: f32, damping: f32, force: f32, torque: f32, soft: u32);
    fn jw_save(w: *mut RawWorld, out: *mut u8, room: u64, moving_only: u32) -> u64;
    fn jw_restore(w: *mut RawWorld, from: *const u8, size: u64) -> c_int;
    fn jc_new(w: *mut RawWorld, p: *const f64, half: f32, r: f32) -> *mut RawWalker;
    fn jc_free(c: *mut RawWalker);
    fn jc_step(w: *mut RawWorld, c: *mut RawWalker, walk: *const f32, dt: f32);
    fn jc_get(c: *const RawWalker, p: *mut f64);
    fn jw_double() -> u32;
}

/// Whether this build of Jolt holds positions in double precision.
pub fn double() -> bool {
    // SAFETY: a function without arguments or state.
    unsafe { jw_double() == 1 }
}

impl World {
    /// How much of `to` a shape goes before it touches something.
    pub fn cast(&self, shape: &Shape, from: DVec3, to: Vec3, skip: Id) -> f32 {
        // SAFETY: as in the calls below.
        unsafe { jw_cast(self.raw, shape.0.0, from.to_array().as_ptr(), to.to_array().as_ptr(), skip) }
    }
}

struct ShapeHandle(*const RawShape);
// SAFETY: a Jolt shape never changes once made, and its count of owners is atomic.
unsafe impl Send for ShapeHandle {}
// SAFETY: as above.
unsafe impl Sync for ShapeHandle {}
impl Drop for ShapeHandle {
    fn drop(&mut self) {
        // SAFETY: the one reference that `js_*` took for this handle.
        unsafe { js_free(self.0) }
    }
}

#[derive(Clone)]
pub struct Shape(Arc<ShapeHandle>);

pub struct World {
    raw: *mut RawWorld,
    given: u32,
    soft: Vec<bool>,
    /// The shapes of the bodies, kept alive as long as a copy may make one again.
    shapes: Vec<Shape>,
    /// Leaves the bodies that never move out of the copies.
    moving_only: bool,
    /// Holds the bodies added next to the plane of x and y.
    pub flat: bool,
}
// SAFETY: the world is used by one thread at a time, through `&mut`; its reads take no lock but
// change nothing.
unsafe impl Send for World {}

impl Drop for World {
    fn drop(&mut self) {
        // SAFETY: made by `jw_new`, freed once.
        unsafe { jw_free(self.raw) }
    }
}

pub struct Copy {
    pub bytes: Vec<u8>,
    size: usize,
    given: u32,
}

pub struct Walker(*mut RawWalker);
// SAFETY: used with its world, by one thread at a time.
unsafe impl Send for Walker {}
impl Drop for Walker {
    fn drop(&mut self) {
        // SAFETY: made by `jc_new`, freed once.
        unsafe { jc_free(self.0) }
    }
}

// SAFETY, for every call below: the pointers come from arrays that outlive the call, of the lengths
// that the C layer reads; the world and the walkers are alive as long as their owners.
impl Phys for World {
    type Shape = Shape;
    type Copy = Copy;
    type Walker = Walker;
    const NAME: &'static str = "jolt";
    const LEAD: f32 = 0.0;
    /// It takes the ground's speed where the walker stands, so the ground must not have moved yet.
    const WALKS_FIRST: bool = true;

    fn ball(r: f32) -> Shape {
        Shape(Arc::new(ShapeHandle(unsafe { js_ball(r) })))
    }
    fn boxed(half: Vec3) -> Shape {
        Shape(Arc::new(ShapeHandle(unsafe { js_box(half.to_array().as_ptr()) })))
    }
    fn capsule(half: f32, r: f32) -> Shape {
        Shape(Arc::new(ShapeHandle(unsafe { js_capsule(half, r) })))
    }
    fn mesh(vertices: &[Vec3], triangles: &[[u32; 3]]) -> Shape {
        let flat: Vec<f32> = vertices.iter().flat_map(|v| v.to_array()).collect();
        // Jolt's triangles face the way that the trial's do.
        let raw = unsafe { js_mesh(flat.as_ptr(), vertices.len() as u32, triangles.as_ptr().cast(), triangles.len() as u32) };
        assert!(!raw.is_null(), "a mesh");
        Shape(Arc::new(ShapeHandle(raw)))
    }

    fn new(max: u32, threads: usize, gravity: Vec3) -> Self {
        let raw = unsafe { jw_new(max.max(64), threads as u32, gravity.to_array().as_ptr()) };
        Self { raw, given: 0, soft: Vec::new(), shapes: Vec::new(), moving_only: false, flat: false }
    }
    fn add(&mut self, d: &Desc, shape: &Shape) -> Id {
        let raw = RawDesc {
            position: d.p.to_array(),
            rotation: d.q.to_array(),
            linear: d.lin.to_array(),
            angular: d.ang.to_array(),
            mass: d.mass,
            friction: d.friction,
            restitution: d.restitution,
            pull: d.pull,
            linear_damping: 0.0,
            angular_damping: 0.0,
            kind: d.kind as u32,
            team: d.team,
            can_sleep: u32::from(d.can_sleep),
            fast: u32::from(d.fast),
            flat: u32::from(self.flat),
        };
        let id = self.given;
        self.shapes.truncate(id as usize);
        self.shapes.push(shape.clone());
        unsafe { jw_add(self.raw, id, &raw, shape.0.0) };
        self.given += 1;
        id
    }
    fn remove(&mut self, id: Id) {
        unsafe { jw_remove(self.raw, id) }
    }
    fn settle(&mut self) {
        unsafe { jw_settle(self.raw) }
    }
    fn step(&mut self, dt: f32) {
        unsafe { jw_step(self.raw, dt) }
    }
    fn given(&self) -> u32 {
        self.given
    }
    fn get(&self, id: Id) -> Option<Body> {
        let (mut p, mut r) = ([0.0; 3], [0.0; 10]);
        let awake = unsafe { jw_get(self.raw, id, p.as_mut_ptr(), r.as_mut_ptr()) };
        (awake >= 0).then(|| Body {
            p: DVec3::from_array(p),
            q: Quat::from_xyzw(r[0], r[1], r[2], r[3]),
            lin: Vec3::new(r[4], r[5], r[6]),
            ang: Vec3::new(r[7], r[8], r[9]),
            awake: awake == 1,
        })
    }
    fn set_pose(&mut self, id: Id, p: DVec3, q: Quat) {
        unsafe { jw_set_pose(self.raw, id, p.to_array().as_ptr(), q.to_array().as_ptr()) }
    }
    fn set_velocity(&mut self, id: Id, lin: Vec3, ang: Vec3) {
        unsafe { jw_set_velocity(self.raw, id, lin.to_array().as_ptr(), ang.to_array().as_ptr()) }
    }
    fn lead(&mut self, id: Id, p: DVec3, q: Quat, dt: f32) {
        unsafe { jw_lead(self.raw, id, p.to_array().as_ptr(), q.to_array().as_ptr(), dt) }
    }
    fn set_kind(&mut self, id: Id, kind: Kind) {
        unsafe { jw_set_kind(self.raw, id, kind as u32) }
    }
    fn set_pull(&mut self, id: Id, pull: f32) {
        unsafe { jw_set_pull(self.raw, id, pull) }
    }
    fn push(&mut self, id: Id, force: Vec3, torque: Vec3) {
        unsafe { jw_push(self.raw, id, force.to_array().as_ptr(), torque.to_array().as_ptr()) }
    }
    fn ray(&self, from: DVec3, to: Vec3, skip: Id, fixed_only: bool) -> Option<Hit> {
        let mut hit = [0.0; 4];
        let body = unsafe { jw_ray(self.raw, from.to_array().as_ptr(), to.to_array().as_ptr(), skip, u32::from(fixed_only), hit.as_mut_ptr()) };
        (body >= 0).then(|| Hit { fraction: hit[0], normal: Vec3::new(hit[1], hit[2], hit[3]) })
    }

    fn joint(&mut self, a: Id, b: Id, at_a: Vec3, at_b: Vec3, soft: bool) -> u32 {
        self.soft.push(soft);
        unsafe { jw_joint(self.raw, a, b, at_a.to_array().as_ptr(), at_b.to_array().as_ptr(), u32::from(soft)) }
    }
    fn joint_lead(&mut self, joint: u32, q: Quat, spin: Vec3, hold: Hold) {
        let soft = u32::from(self.soft[joint as usize]);
        unsafe {
            jw_joint_lead(self.raw, joint, q.to_array().as_ptr(), spin.to_array().as_ptr(), hold.hz, hold.damping, hold.force, hold.torque, soft);
        }
    }

    fn lean(&mut self, on: bool) -> bool {
        self.moving_only = on;
        true
    }
    fn copy(&self) -> Copy {
        let mut copy = Copy { bytes: Vec::new(), size: 0, given: 0 };
        self.copy_into(&mut copy);
        copy
    }
    fn copy_into(&self, copy: &mut Copy) {
        copy.given = self.given;
        loop {
            let room = copy.bytes.len();
            copy.size = unsafe { jw_save(self.raw, copy.bytes.as_mut_ptr(), room as u64, u32::from(self.moving_only)) } as usize;
            if copy.size <= room {
                return;
            }
            // Room for the contacts to come, or each copy that has grown would be made twice.
            copy.bytes.resize(if room == 0 { copy.size } else { copy.size * 5 / 4 }, 0);
        }
    }
    fn restore(&mut self, copy: &Copy) {
        let done = unsafe { jw_restore(self.raw, copy.bytes.as_ptr(), copy.size as u64) };
        assert_eq!(done, 1, "Jolt refused its own copy");
        self.given = copy.given;
    }

    fn walker(&mut self, p: DVec3, half: f32, r: f32) -> Walker {
        Walker(unsafe { jc_new(self.raw, p.to_array().as_ptr(), half, r) })
    }
    fn walk(&mut self, walker: &mut Walker, walk: Vec3, dt: f32) {
        unsafe { jc_step(self.raw, walker.0, walk.to_array().as_ptr(), dt) }
    }
    fn walker_at(&self, walker: &Walker) -> DVec3 {
        let mut p = [0.0; 3];
        unsafe { jc_get(walker.0, p.as_mut_ptr()) };
        DVec3::from_array(p)
    }
}
