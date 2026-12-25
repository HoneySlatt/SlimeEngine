//! 2D: Rapier's own library for it, and Jolt with its bodies held to a plane.

use std::time::Instant;

use glam::{DVec3, Quat, Vec3};
use rapier2d::parry::query::ShapeCastOptions;
use rapier2d::prelude::*;

use crate::jolt;
use crate::phys::{Desc, Hash, Kind, Phys};
use crate::time::{Samples, tell};

const STEP: f32 = 1.0 / 60.0;

fn room(count: usize, threads: usize) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    #[cfg(feature = "threads")]
    w.set_thread_pool(Some(crate::pool(threads)));
    let _ = threads;
    w.insert(RigidBodyBuilder::fixed().translation(Vector::new(0.0, -1.0)), ColliderBuilder::cuboid(100.0, 1.0));
    for n in 0..count {
        let (column, row) = ((n / 6) as f32, (n % 6) as f32);
        let p = Vector::new(column * 1.6 - 40.0 + 0.05 * (n % 3) as f32, 0.6 + row * 1.05);
        w.insert(RigidBodyBuilder::dynamic().translation(p).can_sleep(false), ColliderBuilder::cuboid(0.4, 0.5).friction(0.6));
    }
    w
}

fn hash(w: &PhysicsWorld) -> u64 {
    let mut h = Hash::new();
    for (_, b) in w.bodies.iter() {
        for x in [b.translation().x, b.translation().y, b.rotation().angle(), b.linvel().x, b.linvel().y, b.angvel()] {
            h.word(u64::from(x.to_bits()));
        }
    }
    h.0
}

pub fn check() {
    // The hero's box, led exactly: cast, then moved to where the cast stops.
    let mut w = PhysicsWorld::new();
    w.insert(RigidBodyBuilder::fixed().translation(Vector::new(10.0, 0.0)), ColliderBuilder::cuboid(0.5, 20.0));
    let (lift, _) = w.insert(RigidBodyBuilder::kinematic_position_based().translation(Vector::new(0.0, -1.0)), ColliderBuilder::cuboid(2.0, 0.5));
    w.detect_collisions(&(), &());
    let hero = Cuboid::new(Vector::new(0.4, 0.5));
    let mut p = Vector::new(0.0, 0.0);
    let mut worst_lift = 0.0f32;
    for step in 0..120 {
        let before = w.bodies[lift].translation().y;
        let y = -1.0 + 0.02 * (step + 1) as f32;
        w.bodies[lift].set_next_kinematic_position(Pose::translation(0.0, y));
        w.step();
        p.y += w.bodies[lift].translation().y - before;
        worst_lift = worst_lift.max((p.y - 0.5 - (w.bodies[lift].translation().y + 0.5)).abs());
    }
    let start = p;
    for _ in 0..120 {
        let wanted = Vector::new(0.2, 0.0);
        let filter = QueryFilter::default().exclude_rigid_body(lift);
        let options = ShapeCastOptions { max_time_of_impact: 1.0, ..ShapeCastOptions::default() };
        let free = w.query_pipeline_with_filter(filter).cast_shape(&Pose::from_translation(p), wanted, &hero, options).map_or(1.0, |(_, hit)| hit.time_of_impact);
        p += wanted * free;
    }
    let off = (p.x - (10.0 - 0.5 - 0.4)).abs();
    let yes = off < 0.001 && worst_lift < 0.001 && (p.y - start.y).abs() < 0.001;
    println!("Q21  rapier2d   {} a box led by casts: {off:.6} from the wall it stops at, {worst_lift:.6} from its lift at most", if yes { "yes" } else { "NO " });
    let run = |threads| {
        let mut w = room(300, threads);
        (0..600).map(|_| { w.integration_parameters.dt = STEP; w.step(); hash(&w) }).collect::<Vec<_>>()
    };
    let one = run(1);
    let same: Vec<_> = [1, 2, 4, 8].map(|t| (t, one.iter().zip(&run(t)).position(|(a, b)| a != b))).to_vec();
    println!("Q15  rapier2d   {} 300 bodies in 2D, 600 steps, the step at which each count of threads parts from one: {same:?}", if same.iter().all(|s| s.1.is_none()) { "yes" } else { "NO " });
}

fn jolt_room(count: usize, threads: usize) -> jolt::World {
    let mut w = jolt::World::new(1024, threads, Vec3::Y * -9.81);
    w.add(&Desc::fixed(DVec3::Y * -1.0), &jolt::World::boxed(Vec3::new(100.0, 1.0, 1.0)));
    w.flat = true;
    let shape = jolt::World::boxed(Vec3::new(0.4, 0.5, 0.5));
    for n in 0..count {
        let (column, row) = ((n / 6) as f64, (n % 6) as f64);
        let p = DVec3::new(column * 1.6 - 40.0 + 0.05 * (n % 3) as f64, 0.6 + row * 1.05, 0.0);
        w.add(&Desc::loose(p, 0.8), &shape);
    }
    w.settle();
    w
}

pub fn check_jolt() {
    let mut w = jolt::World::new(64, 1, Vec3::ZERO);
    w.add(&Desc::fixed(DVec3::X * 10.0), &jolt::World::boxed(Vec3::new(0.5, 20.0, 1.0)));
    let lift = w.add(&Desc::new(Kind::Led, DVec3::Y * -1.0), &jolt::World::boxed(Vec3::new(2.0, 0.5, 1.0)));
    w.settle();
    let hero = jolt::World::boxed(Vec3::new(0.4, 0.5, 0.5));
    let (mut p, mut worst_lift) = (DVec3::ZERO, 0.0f64);
    for step in 0..120 {
        let before = w.get(lift).unwrap().p.y;
        w.lead(lift, DVec3::Y * (-1.0 + 0.02 * f64::from(step + 1)), Quat::IDENTITY, STEP);
        w.step(STEP);
        let now = w.get(lift).unwrap().p.y;
        p.y += now - before;
        worst_lift = worst_lift.max((p.y - now - 1.0).abs());
    }
    for _ in 0..120 {
        p.x += 0.2 * f64::from(w.cast(&hero, p, Vec3::X * 0.2, lift));
    }
    let off = (p.x - (10.0 - 0.5 - 0.4)).abs();
    println!("Q21  jolt       {} a box led by casts: {off:.6} from the wall it stops at, {worst_lift:.6} from its lift at most", if off < 0.001 && worst_lift < 0.001 { "yes" } else { "NO " });
    let run = |threads| {
        let mut w = jolt_room(300, threads);
        let hashes: Vec<_> = (0..600).map(|_| { w.step(STEP); Phys::hash(&w) }).collect();
        let out = (1..w.given()).map(|id| w.get(id).unwrap()).map(|b| b.p.z.abs().max(f64::from(b.q.x.abs().max(b.q.y.abs())))).fold(0.0, f64::max);
        (hashes, out)
    };
    let (one, out) = run(1);
    let same: Vec<_> = [1, 2, 4, 8].map(|t| (t, one.iter().zip(&run(t).0).position(|(a, b)| a != b))).to_vec();
    println!("Q15  jolt       {} 300 bodies held to a plane, 600 steps, the step at which each count of threads parts from one: {same:?}; out of the plane by {out} at most", if same.iter().all(|s| s.1.is_none()) { "yes" } else { "NO " });
}

pub fn time_jolt() {
    for threads in [1, 4] {
        let mut w = jolt_room(300, threads);
        let mut s = Samples::new();
        for n in 0..1100 {
            let from = Instant::now();
            w.step(STEP);
            if n >= 100 {
                s.add(from.elapsed().as_nanos() as u64);
            }
        }
        tell("Q21", "jolt", threads, "2D, held to a plane: a step of 300 awake bodies", s, 1160.0);
    }
}

pub fn time() {
    // Without its threads, Rapier has one alone: `plain` takes that time, the other builds the second.
    for threads in if cfg!(feature = "threads") { [4].as_slice() } else { &[1] }.iter().copied() {
        let mut w = room(300, threads);
        let mut s = Samples::new();
        for n in 0..1100 {
            let from = Instant::now();
            w.step();
            if n >= 100 {
                s.add(from.elapsed().as_nanos() as u64);
            }
        }
        tell("Q21", "rapier2d", threads, "2D: a step of 300 awake bodies", s, 1160.0);
    }
}
