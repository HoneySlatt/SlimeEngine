//! What the trial asks of a physics library, so that each scene is written once.

use glam::{DVec3, Quat, Vec3};

pub type Id = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Never moves.
    Fixed = 0,
    /// Led to a pose, pushing what it meets.
    Led = 1,
    /// Moved by forces.
    Loose = 2,
}

#[derive(Clone, Copy, Debug)]
pub struct Desc {
    pub kind: Kind,
    pub p: DVec3,
    pub q: Quat,
    pub lin: Vec3,
    pub ang: Vec3,
    pub mass: f32,
    pub friction: f32,
    pub restitution: f32,
    /// How much of the world's gravity it feels.
    pub pull: f32,
    /// Bodies of one team pass through each other; 0 for none.
    pub team: u32,
    pub can_sleep: bool,
    /// Swept from one step to the next, so as not to pass through a wall.
    pub fast: bool,
}

impl Desc {
    pub fn new(kind: Kind, p: DVec3) -> Self {
        Self {
            kind,
            p,
            q: Quat::IDENTITY,
            lin: Vec3::ZERO,
            ang: Vec3::ZERO,
            mass: 1.0,
            friction: 0.6,
            restitution: 0.0,
            pull: 1.0,
            team: 0,
            can_sleep: false,
            fast: false,
        }
    }
    pub fn fixed(p: DVec3) -> Self {
        Self::new(Kind::Fixed, p)
    }
    pub fn led(p: DVec3) -> Self {
        Self::new(Kind::Led, p)
    }
    pub fn loose(p: DVec3, mass: f32) -> Self {
        Self { mass, ..Self::new(Kind::Loose, p) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub p: DVec3,
    pub q: Quat,
    pub lin: Vec3,
    pub ang: Vec3,
    pub awake: bool,
}

pub struct Hit {
    pub fraction: f32,
    pub normal: Vec3,
}

/// How strongly a joint's motors hold their target.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// The frequency of the spring that brings the joint to its target; 0 lets it go.
    pub hz: f32,
    pub damping: f32,
    pub force: f32,
    pub torque: f32,
}

pub trait Phys: Sized + Send {
    type Shape: Clone + Send + Sync;
    type Copy: Send;
    type Walker: Send;
    const NAME: &'static str;
    /// Where in the step a moving joint's target is read, from 0, its start, to 1, its end. The
    /// target's speed carries it through the step already: the end's would count it twice.
    const LEAD: f32;
    /// Whether a walker is moved before the world's step, or after it.
    const WALKS_FIRST: bool;

    fn ball(r: f32) -> Self::Shape;
    fn boxed(half: Vec3) -> Self::Shape;
    /// Along y; `half` is half the length of its straight part.
    fn capsule(half: f32, r: f32) -> Self::Shape;
    fn mesh(vertices: &[Vec3], triangles: &[[u32; 3]]) -> Self::Shape;

    fn new(max: u32, threads: usize, gravity: Vec3) -> Self;
    fn add(&mut self, desc: &Desc, shape: &Self::Shape) -> Id;
    #[allow(dead_code)]
    fn remove(&mut self, id: Id);
    /// Makes what was added found by casts, before a first step.
    fn settle(&mut self);
    fn step(&mut self, dt: f32);
    /// How many identities were given, those of bodies removed since included.
    fn given(&self) -> u32;
    fn get(&self, id: Id) -> Option<Body>;
    fn set_pose(&mut self, id: Id, p: DVec3, q: Quat);
    fn set_velocity(&mut self, id: Id, lin: Vec3, ang: Vec3);
    /// Leads a `Led` body to a pose by the end of the next step of `dt`.
    fn lead(&mut self, id: Id, p: DVec3, q: Quat, dt: f32);
    fn set_kind(&mut self, id: Id, kind: Kind);
    fn set_pull(&mut self, id: Id, pull: f32);
    /// A force and a torque, for the next step alone.
    fn push(&mut self, id: Id, force: Vec3, torque: Vec3);
    fn ray(&self, from: DVec3, to: Vec3, skip: Id, fixed_only: bool) -> Option<Hit>;

    /// Joins two bodies at a point of each; `soft` holds even their places by motors.
    fn joint(&mut self, a: Id, b: Id, at_a: Vec3, at_b: Vec3, soft: bool) -> u32;
    /// Leads a joint: `q` is the pose of `b` seen from `a`, `spin` its speed in `b`'s frame.
    fn joint_lead(&mut self, joint: u32, q: Quat, spin: Vec3, hold: Hold);

    /// Leaves the bodies that never move out of the copies, or not; false where the library cannot.
    fn lean(&mut self, _on: bool) -> bool {
        false
    }
    fn copy(&self) -> Self::Copy;
    /// Copies again into a former copy, whose memory is used again where the library allows it.
    fn copy_into(&self, copy: &mut Self::Copy);
    fn restore(&mut self, copy: &Self::Copy);

    fn walker(&mut self, p: DVec3, half: f32, r: f32) -> Self::Walker;
    /// Walks at `walk`, relative to what it stands on, for one step.
    fn walk(&mut self, walker: &mut Self::Walker, walk: Vec3, dt: f32);
    fn walker_at(&self, walker: &Self::Walker) -> DVec3;

    /// The bits of every body, in the order of their identities.
    fn hash(&self) -> u64 {
        let mut h = Hash::new();
        for id in 0..self.given() {
            match self.get(id) {
                None => h.word(u64::MAX),
                Some(b) => {
                    for x in b.p.to_array() {
                        h.word(x.to_bits());
                    }
                    for x in b.q.to_array().into_iter().chain(b.lin.to_array()).chain(b.ang.to_array()) {
                        h.word(u64::from(x.to_bits()));
                    }
                    h.word(u64::from(b.awake));
                }
            }
        }
        h.0
    }
}

/// A plain hash of 64 bits, quick enough to run at each step.
pub struct Hash(pub u64);

impl Hash {
    pub fn new() -> Self {
        Self(0x9e37_79b9_7f4a_7c15)
    }
    pub fn word(&mut self, w: u64) {
        self.0 = (self.0 ^ w).wrapping_mul(0xff51_afd7_ed55_8ccd).rotate_left(29);
    }
}
