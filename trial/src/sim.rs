//! The scenes, each made once for both libraries, and a step of them: what is led, the fast group,
//! the library's step, the game's rules.

use std::time::Instant;

use glam::{DVec3, Quat, Vec3};

use crate::car::{Car, InWorld};
use crate::person::Person;
use crate::phys::{Desc, Hash, Id, Phys};
use crate::state::{State, draw};

pub const DT: f64 = 1.0 / 60.0;
pub const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

/// Something led along a circle: a passer-by, a car of the traffic.
#[derive(Clone, Copy)]
pub struct Mover {
    id: Id,
    middle: DVec3,
    radius: f64,
    speed: f64,
    phase: f64,
}

impl Mover {
    fn at(&self, step: u64) -> (DVec3, Quat) {
        let a = self.phase + self.speed / self.radius * step as f64 * DT;
        (self.middle + DVec3::new(a.cos(), 0.0, a.sin()) * self.radius, Quat::from_rotation_y(-a as f32))
    }
}

pub struct Sim<P: Phys> {
    pub w: P,
    pub state: State,
    pub awake: Vec<Id>,
    pub people: Vec<Person>,
    pub movers: Vec<Mover>,
    pub car: Option<InWorld>,
    /// Led by its speed, as a player's body.
    pub hero: Option<Id>,
    /// What enters the world, and at which step.
    pub adds: Vec<(u64, Desc, P::Shape)>,
    pub step: u64,
}

pub struct SimCopy<P: Phys> {
    pub w: P::Copy,
    pub state: State,
    awake: Vec<Id>,
    people: Vec<Person>,
    car: Option<InWorld>,
    pub step: u64,
}

/// What a step took, in nanoseconds.
#[derive(Clone, Copy, Default)]
pub struct Took {
    pub library: u64,
    pub whole: u64,
}

pub fn hero_walk(step: u64) -> Vec3 {
    let a = step as f32 * 0.02;
    Vec3::new(a.cos(), 0.0, a.sin()) * 5.0
}

impl<P: Phys> Sim<P> {
    fn empty(max: u32, threads: usize, bytes: usize, things: usize) -> Self {
        Self {
            w: P::new(max, threads, GRAVITY),
            state: State::new(things, bytes),
            awake: Vec::new(),
            people: Vec::new(),
            movers: Vec::new(),
            car: None,
            hero: None,
            adds: Vec::new(),
            step: 0,
        }
    }

    pub fn step(&mut self) -> Took {
        let start = Instant::now();
        let dt = DT as f32;
        for n in 0..self.adds.len() {
            if self.adds[n].0 == self.step {
                let id = self.w.add(&self.adds[n].1, &self.adds[n].2);
                self.awake.push(id);
            }
        }
        for m in &self.movers {
            let (p, q) = m.at(self.step + 1);
            self.w.lead(m.id, p, q, dt);
        }
        for person in &mut self.people {
            person.before(&mut self.w, self.step, dt);
        }
        if let Some(hero) = self.hero {
            let b = self.w.get(hero).expect("a hero");
            let walk = hero_walk(self.step);
            self.w.set_velocity(hero, Vec3::new(walk.x, b.lin.y, walk.z), Vec3::ZERO);
        }
        let told = self.car.as_mut().map(|car| car.before(&mut self.w, &Car::script(self.step), DT));
        let library = Instant::now();
        self.w.step(dt);
        let library = library.elapsed().as_nanos() as u64;
        if let Some(car) = &mut self.car {
            car.after(&self.w, told.expect("told"));
        }
        self.step += 1;
        self.state.rules(&self.w, &self.awake, self.step);
        Took { library, whole: start.elapsed().as_nanos() as u64 }
    }

    pub fn copy(&self) -> SimCopy<P> {
        SimCopy {
            w: self.w.copy(),
            state: self.state.clone(),
            awake: self.awake.clone(),
            people: self.people.clone(),
            car: self.car.clone(),
            step: self.step,
        }
    }
    pub fn copy_into(&self, copy: &mut SimCopy<P>) {
        self.w.copy_into(&mut copy.w);
        self.state.copy_into(&mut copy.state);
        copy.awake.clone_from(&self.awake);
        copy.people.clone_from(&self.people);
        copy.car.clone_from(&self.car);
        copy.step = self.step;
    }
    pub fn restore(&mut self, copy: &SimCopy<P>) {
        self.w.restore(&copy.w);
        copy.state.copy_into(&mut self.state);
        self.awake.clone_from(&copy.awake);
        self.people.clone_from(&copy.people);
        self.car.clone_from(&copy.car);
        self.step = copy.step;
    }

    /// The bits of the library's bodies and of the game's state.
    pub fn hash(&self) -> u64 {
        let mut h = Hash::new();
        h.word(self.w.hash());
        h.word(self.state.hash());
        if let Some(car) = &self.car {
            for x in car.car.p.to_array().into_iter().chain(car.car.v.to_array()).chain(car.car.w.to_array()) {
                h.word(x.to_bits());
            }
            car.car.wheels.iter().for_each(|w| h.word(w.spin.to_bits()));
        }
        h.0
    }
}

/// Boxes in heaps of five, `count` in all, a heap every `apart` metres.
fn heaps<P: Phys>(sim: &mut Sim<P>, count: usize, at: DVec3, apart: f64) {
    let shapes = [P::boxed(Vec3::splat(0.25)), P::boxed(Vec3::new(0.3, 0.15, 0.2)), P::ball(0.22)];
    let side = (count as f64 / 5.0).sqrt().ceil() as usize;
    for n in 0..count {
        let (heap, floor) = (n / 5, n % 5);
        let jitter = |k: u64| f64::from(draw(7, k, n as u64)) - 0.5;
        let p = at + DVec3::new((heap % side) as f64 * apart + 0.12 * jitter(0), 0.3 + 0.55 * floor as f64, (heap / side) as f64 * apart + 0.12 * jitter(1));
        let desc = Desc { q: Quat::from_rotation_y(jitter(2) as f32), ..Desc::loose(p, 5.0) };
        let id = sim.w.add(&desc, &shapes[n % 3]);
        sim.awake.push(id);
    }
}

fn floor<P: Phys>(w: &mut P, at: DVec3, half: f32) {
    w.add(&Desc::fixed(at - DVec3::Y), &P::boxed(Vec3::new(half, 1.0, half)));
}

/// The fighting game's: two jointed bodies led by clips, twenty loose ones, ~100 kB. With `blow`, a
/// ball strikes the first after two seconds.
pub fn small<P: Phys>(threads: usize, at: DVec3, blow: bool) -> Sim<P> {
    let mut sim = Sim::<P>::empty(256, threads, 100_000, 64);
    floor(&mut sim.w, at, 30.0);
    for n in 0..2 {
        let person = Person::new(&mut sim.w, at + DVec3::X * (2.0 * n as f64), n + 1);
        sim.awake.extend(&person.parts);
        sim.people.push(person);
    }
    heaps(&mut sim, 20, at + DVec3::new(-3.0, 0.0, 3.0), 1.5);
    if blow {
        let desc = Desc { lin: Vec3::Z * 14.0, pull: 0.0, fast: true, ..Desc::loose(at + DVec3::new(0.05, 1.33, -28.4), 6.0) };
        let id = sim.w.add(&desc, &P::ball(0.12));
        sim.awake.push(id);
    }
    sim.w.settle();
    sim
}

/// A street of `fixed` boxes, walls and steps, around the middle.
pub fn street<P: Phys>(w: &mut P, fixed: usize) {
    floor(w, DVec3::ZERO, 600.0);
    let shapes = [P::boxed(Vec3::new(2.0, 1.5, 0.15)), P::boxed(Vec3::new(0.15, 1.5, 2.0)), P::boxed(Vec3::new(0.5, 0.1, 0.5)), P::boxed(Vec3::new(1.0, 0.4, 0.3))];
    let side = (fixed as f64).sqrt().ceil() as usize;
    for n in 0..fixed - 1 {
        let (x, z) = ((n % side) as f64, (n / side) as f64);
        let half = side as f64 / 2.0;
        // Off the heaps' places, which stand every 6 m.
        let p = DVec3::new((x - half) * 6.0 + 3.0, [1.5, 1.5, 0.1, 0.4][n % 4], (z - half) * 6.0 + 3.0);
        w.add(&Desc::fixed(p), &shapes[n % 4]);
    }
}

/// Loose bodies alone, in heaps along the street of `walls` that never move.
pub fn heaps_in_street<P: Phys>(threads: usize, walls: usize, loose: usize) -> Sim<P> {
    let mut sim = Sim::<P>::empty((walls + loose) as u32 + 2048, threads, 0, walls + loose);
    street(&mut sim.w, walls);
    heaps_between_walls(&mut sim, loose);
    sim.w.settle();
    sim
}

/// The heaps stand on the street's grid of 6 m, between its walls.
fn heaps_between_walls<P: Phys>(sim: &mut Sim<P>, loose: usize) {
    let corner = -((loose as f64 / 5.0).sqrt().ceil() / 2.0).floor() * 6.0;
    heaps(sim, loose, DVec3::new(corner, 0.0, corner), 6.0);
}

/// `bodies` in all, `awake` of them awake: people and cars led, the others loose, in heaps.
pub fn street_scene<P: Phys>(threads: usize, bodies: usize, awake: usize, bytes: usize) -> Sim<P> {
    let mut sim = Sim::<P>::empty(bodies as u32 + 2048, threads, bytes, bodies);
    street(&mut sim.w, bodies - awake);
    let (people, cars) = (awake * 3 / 20, awake * 3 / 200);
    let (person, car) = (P::capsule(0.55, 0.3), P::boxed(Vec3::new(0.9, 0.6, 2.1)));
    for n in 0..people + cars {
        let walks = n < people;
        let side = ((people + cars) as f64).sqrt().ceil();
        let middle = DVec3::new((n as f64 % side - side / 2.0) * 12.0, if walks { 0.86 } else { 0.62 }, ((n as f64 / side).floor() - side / 2.0) * 12.0);
        let (radius, speed) = if walks { (1.4, 1.4) } else { (30.0, 12.0) };
        let mut mover = Mover { id: 0, middle, radius, speed, phase: n as f64 };
        let (p, q) = mover.at(0);
        mover.id = sim.w.add(&Desc { q, ..Desc::led(p) }, if walks { &person } else { &car });
        sim.awake.push(mover.id);
        sim.movers.push(mover);
    }
    let loose = awake - people - cars;
    heaps_between_walls(&mut sim, loose);
    sim.w.settle();
    sim
}

/// The realistic open world's: 20,000 things, 2,000 awake, ~8 MB.
pub fn large<P: Phys>(threads: usize) -> Sim<P> {
    street_scene(threads, 20_000, 2_000, 8_000_000)
}
/// Life and making's: 5,000 things, 200 awake, ~2 MB.
pub fn mid<P: Phys>(threads: usize) -> Sim<P> {
    street_scene(threads, 5_000, 200, 2_000_000)
}

/// A world of about a megabyte, as a search copies for each of its tries.
pub fn tried<P: Phys>(threads: usize) -> Sim<P> {
    street_scene(threads, 1_000, 40, 600_000)
}

/// The shooter's: a map, nine others led, two hundred thrown things, and the player's own body.
pub fn shooter<P: Phys>(threads: usize) -> Sim<P> {
    let mut sim = Sim::<P>::empty(2048, threads, 100_000, 800);
    street(&mut sim.w, 500);
    let hero = sim.w.add(&Desc { friction: 0.0, ..Desc::loose(DVec3::new(0.0, 0.5, 0.0), 80.0) }, &P::ball(0.5));
    sim.awake.push(hero);
    sim.hero = Some(hero);
    let person = P::capsule(0.55, 0.3);
    for n in 0..9 {
        let mut mover = Mover { id: 0, middle: DVec3::new(n as f64 * 7.0 - 28.0, 0.86, 9.0), radius: 3.0, speed: 5.0, phase: n as f64 };
        mover.id = sim.w.add(&Desc::led(mover.at(0).0), &person);
        sim.awake.push(mover.id);
        sim.movers.push(mover);
    }
    let shape = P::ball(0.08);
    for n in 0..200u64 {
        let r = |k| f64::from(draw(3, k, n)) - 0.5;
        let desc = Desc {
            restitution: 0.4,
            lin: Vec3::new(8.0 * r(3) as f32, 5.0, 8.0 * r(4) as f32),
            ..Desc::loose(DVec3::new(60.0 * r(0), 1.0 + 3.0 * (r(1) + 0.5), 60.0 * r(2)), 0.4)
        };
        let id = sim.w.add(&desc, &shape);
        sim.awake.push(id);
    }
    sim.w.settle();
    sim
}

/// The height of the trial's track at a place.
pub fn hill(x: f64, z: f64) -> f64 {
    0.35 * (x * 0.021).sin() + 0.45 * (z * 0.017).sin() + 0.03 * (z * 0.31).sin() * (x * 0.27).cos()
}

/// A kilometre of track on a side, 125,000 triangles, about the middle.
pub fn track<P: Phys>() -> P::Shape {
    let side = 251u32;
    let place = |n: u32| f64::from(n) * 4.0 - 500.0;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for i in 0..side {
        for j in 0..side {
            let (x, z) = (place(i), place(j));
            vertices.push(DVec3::new(x, hill(x, z), z).as_vec3());
            if i + 1 < side && j + 1 < side {
                let n = i * side + j;
                triangles.push([n, n + 1, n + side]);
                triangles.push([n + 1, n + side + 1, n + side]);
            }
        }
    }
    P::mesh(&vertices, &triangles)
}

pub fn at_start(speed: f64) -> Car {
    Car::new(DVec3::new(0.0, hill(0.0, -300.0) + 0.75, -300.0), speed)
}

/// The car among loose crates on the track, with a wall across it.
pub fn drive<P: Phys>(threads: usize, speed: f64, wall: f64) -> Sim<P> {
    let mut sim = Sim::<P>::empty(512, threads, 100_000, 64);
    let track = track::<P>();
    sim.w.add(&Desc { friction: 0.8, ..Desc::fixed(DVec3::ZERO) }, &track);
    sim.w.add(&Desc::fixed(DVec3::new(0.0, 5.0, wall)), &P::boxed(Vec3::new(40.0, 10.0, 0.5)));
    sim.w.settle();
    let shape = P::boxed(Vec3::splat(0.3));
    for n in 0..20u32 {
        let z = -240.0 + f64::from(n / 4) * 0.7;
        let x = f64::from(n % 4) * 0.7 - 1.0;
        let id = sim.w.add(&Desc::loose(DVec3::new(x, hill(x, z) + 0.35, z), 12.0), &shape);
        sim.awake.push(id);
    }
    let car = InWorld::new(&mut sim.w, at_start(speed), 17);
    sim.awake.push(car.body);
    sim.car = Some(car);
    sim
}
