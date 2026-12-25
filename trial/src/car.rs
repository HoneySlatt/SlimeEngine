//! The trial's own car: a rigid chassis on four wheels, each found by a ray, its tyres computed at
//! each sub-step. It knows nothing of a library but the ray that it is given.

use glam::{DQuat, DVec3, Vec3};

use crate::phys::{Desc, Hold, Id, Phys};

pub const MASS: f64 = 1400.0;
/// Half its width, height and length.
pub const HALF: Vec3 = Vec3::new(0.9, 0.45, 2.1);
const INERTIA: DVec3 = DVec3::new(2300.0, 2500.0, 550.0);
const RADIUS: f64 = 0.33;
/// The suspension at rest, from the chassis to the hub.
const TRAVEL: f64 = 0.40;
const SPRING: f64 = 60_000.0;
const DAMPER: f64 = 5_000.0;
const WHEEL_INERTIA: f64 = 1.3;
const HUBS: [DVec3; 4] = [
    DVec3::new(-0.8, -0.15, 1.35),
    DVec3::new(0.8, -0.15, 1.35),
    DVec3::new(-0.8, -0.15, -1.30),
    DVec3::new(0.8, -0.15, -1.30),
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Presses {
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// Its speed of rotation, in radians a second.
    pub spin: f64,
    /// The lateral slip that its tyre has built, which lags behind the road's.
    pub slip: f64,
    pub load: f64,
    pub on_ground: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub p: DVec3,
    pub q: DQuat,
    pub v: DVec3,
    pub w: DVec3,
    pub wheels: [Wheel; 4],
}

/// The force of a tyre for a slip, both without unit: the curve that such models share.
fn grip(slip: f64) -> f64 {
    let (b, c, e) = (10.0, 1.6, 0.3);
    let x = b * slip;
    (c * (x - e * (x - x.atan())).atan()).sin()
}

/// The distance and the normal of the ground along a wheel's ray. One that finds nothing is cast again a
/// millimetre aside: Jolt loses some on the edge between two triangles.
pub fn ground<P: Phys>(world: &P, from: DVec3, to: DVec3, skip: Id) -> Option<(f64, DVec3)> {
    for (n, (x, z)) in [(0.0, 0.0), (0.001, 0.0005), (-0.0005, 0.001), (-0.001, -0.0005)].into_iter().enumerate() {
        if let Some(hit) = world.ray(from + DVec3::new(x, 0.0, z), to.as_vec3(), skip, true) {
            // Lost: the ground was there, well within reach. Others only just fell short of it.
            if n > 0 && (from + to * 0.98).y < crate::sim::hill(from.x, from.z) - 0.01 {
                crate::check::MISSED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            return Some((f64::from(hit.fraction) * to.length(), hit.normal.as_dvec3()));
        }
    }
    None
}

impl Car {
    pub fn new(p: DVec3, speed: f64) -> Self {
        let wheel = Wheel { spin: speed / RADIUS, ..Wheel::default() };
        Self { p, q: DQuat::IDENTITY, v: DVec3::Z * speed, w: DVec3::ZERO, wheels: [wheel; 4] }
    }

    /// The force and the torque that the road gives the chassis, each wheel turned by `dt`. `ray`
    /// gives the distance and the normal of the ground, from a point, straight down the suspension.
    pub fn road(&mut self, presses: &Presses, dt: f64, ray: &mut impl FnMut(DVec3, DVec3) -> Option<(f64, DVec3)>) -> (DVec3, DVec3) {
        let (mut force, mut torque) = (DVec3::ZERO, DVec3::ZERO);
        let down = self.q * -DVec3::Y;
        for (n, wheel) in self.wheels.iter_mut().enumerate() {
            let hub = self.p + self.q * HUBS[n];
            let reach = TRAVEL + RADIUS;
            let front = n < 2;
            let drive = if front { 0.0 } else { presses.throttle * 1600.0 };
            let brake = presses.brake * if front { 2200.0 } else { 1200.0 };
            let Some((distance, normal)) = ray(hub, down * reach) else {
                wheel.load = 0.0;
                wheel.slip = 0.0;
                wheel.on_ground = false;
                wheel.spin += drive / WHEEL_INERTIA * dt;
                continue;
            };
            let arm = hub + down * distance - self.p;
            let velocity = self.v + self.w.cross(arm);
            let press = SPRING * (reach - distance) - DAMPER * velocity.dot(normal);
            wheel.load = press.max(0.0);
            wheel.on_ground = true;
            let steer = if front { presses.steer } else { 0.0 };
            let ahead = self.q * DVec3::new(steer.sin(), 0.0, steer.cos());
            let ahead = (ahead - normal * ahead.dot(normal)).normalize();
            let aside = normal.cross(ahead);
            let (along, across) = (velocity.dot(ahead), velocity.dot(aside));
            // Under 3 m/s the slip is measured against 3 m/s: it has no meaning at rest.
            let speed = along.abs().max(3.0);
            // The tyre bends before it slides: its lateral slip follows over 0.3 m of road.
            let follow = (speed * dt / 0.3).min(1.0);
            wheel.slip += (across / speed - wheel.slip) * follow;
            let stretch = (wheel.spin * RADIUS - along) / speed;
            let both = (stretch * stretch + wheel.slip * wheel.slip).sqrt().max(1e-9);
            let most = 1.15 * wheel.load * grip(both);
            let (pull, side) = (most * stretch / both, -most * wheel.slip / both);
            let f = normal * wheel.load + ahead * pull + aside * side;
            force += f;
            torque += arm.cross(f);
            let free = wheel.spin + (drive - pull * RADIUS) / WHEEL_INERTIA * dt;
            let stop = brake / WHEEL_INERTIA * dt;
            wheel.spin = free.signum() * (free.abs() - stop).max(0.0);
        }
        let speed = self.v.length();
        force -= self.v * (0.42 * speed);
        (force, torque)
    }

    /// Moves the chassis under a force, `dt` later.
    pub fn go(&mut self, force: DVec3, torque: DVec3, gravity: DVec3, dt: f64) {
        self.v += (force / MASS + gravity) * dt;
        let own = self.q.inverse() * torque;
        let w = self.q.inverse() * self.w;
        let turn = own - w.cross(INERTIA * w);
        self.w += self.q * (turn / INERTIA) * dt;
        self.p += self.v * dt;
        self.q = (DQuat::from_scaled_axis(self.w * dt) * self.q).normalize();
    }

    /// `steps` sub-steps of `dt` in all, on the fixed bodies of `world`.
    pub fn drive<P: Phys>(&mut self, world: &P, presses: &Presses, gravity: DVec3, dt: f64, steps: u32) {
        let h = dt / f64::from(steps);
        let mut ray = |from: DVec3, to: DVec3| ground(world, from, to, Id::MAX >> 9);
        for _ in 0..steps {
            let (force, torque) = self.road(presses, h, &mut ray);
            self.go(force, torque, gravity, h);
        }
    }

    pub fn finite(&self) -> bool {
        self.p.is_finite() && self.v.is_finite() && self.w.is_finite() && self.q.is_finite()
    }

    pub fn desc(&self) -> Desc {
        Desc {
            q: self.q.as_quat(),
            lin: self.v.as_vec3(),
            pull: 0.0,
            friction: 0.4,
            fast: true,
            ..Desc::loose(self.p, MASS as f32)
        }
    }

    /// What the script of the trial presses at a step: away, a slalom under grip, the brakes.
    pub fn script(step: u64) -> Presses {
        let t = step as f64 / 60.0;
        let steer = if t < 1.0 { 0.0 } else { 0.012 * ((t - 1.0) * 1.3).sin() };
        Presses { throttle: if t < 7.5 { 0.55 } else { 0.0 }, brake: if t < 8.5 { 0.0 } else { 0.35 }, steer }
    }
}

/// The car in the world of everything else: a body of the library's, whose speed the car writes
/// before a step and reads after it. What the solver changed of it is what the car struck.
#[derive(Clone)]
pub struct InWorld {
    pub car: Car,
    pub body: Id,
    pub steps: u32,
    /// The largest change of speed that a step brought back.
    pub struck: f64,
}

impl InWorld {
    pub fn new<P: Phys>(world: &mut P, car: Car, steps: u32) -> Self {
        let shape = P::boxed(HALF);
        let body = world.add(&car.desc(), &shape);
        Self { car, body, steps, struck: 0.0 }
    }

    /// The car's fast group, before the world's step: the body will be, at the step's end, where
    /// the car is, unless something stands there.
    pub fn before<P: Phys>(&mut self, world: &mut P, presses: &Presses, dt: f64) -> (DVec3, DVec3) {
        let (p, q) = (self.car.p, self.car.q);
        self.car.drive(world, presses, DVec3::Y * -9.81, dt, self.steps);
        self.lead(world, p, q, dt)
    }

    pub fn lead<P: Phys>(&self, world: &mut P, p: DVec3, q: DQuat, dt: f64) -> (DVec3, DVec3) {
        let v = (self.car.p - p) / dt;
        let mut turn = self.car.q * q.inverse();
        if turn.w < 0.0 {
            turn = -turn;
        }
        let w = turn.to_scaled_axis() / dt;
        world.set_velocity(self.body, v.as_vec3(), w.as_vec3());
        (v, w)
    }

    /// After the world's step: takes back what was struck.
    pub fn after<P: Phys>(&mut self, world: &P, (v, w): (DVec3, DVec3)) {
        let body = world.get(self.body).expect("the car's body");
        let (dv, dw) = (body.lin.as_dvec3() - v.as_vec3().as_dvec3(), body.ang.as_dvec3() - w.as_vec3().as_dvec3());
        if dv.length() > 1e-3 || dw.length() > 1e-3 {
            self.struck = self.struck.max(dv.length());
            self.car.v += dv;
            self.car.w += dw;
            self.car.p = body.p;
            self.car.q = body.q.as_dquat().normalize();
        } else {
            // Nothing struck: the car's own figures, finer than the body's. The body follows.
            world_follow(&mut self.car, body.p);
        }
    }
}

/// A body in single precision drifts from the car by its rounding: past a millimetre, it is told.
fn world_follow(car: &mut Car, body: DVec3) {
    if (car.p - body).length() > 1e-3 {
        car.p = body;
    }
}

/// A hold that lets go.
pub const LIMP: Hold = Hold { hz: 0.0, damping: 0.0, force: 0.0, torque: 0.0 };
