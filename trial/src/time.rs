//! The times: each run's median and 99th percentile, in microseconds.

use std::hint::black_box;
use std::time::Instant;

use glam::{DVec3, Vec3};

use crate::car::{Car, Presses};
use crate::check::{Fast, rubble};
use crate::phys::{Desc, Kind, Phys};
use crate::sim::{DT, GRAVITY, Sim, at_start, large, mid, tried, shooter, small, track};
use crate::state::State;

pub struct Samples(Vec<f64>);

impl Samples {
    pub fn new() -> Self {
        Self(Vec::new())
    }
    pub fn add(&mut self, ns: u64) {
        self.0.push(ns as f64 / 1000.0);
    }
    pub fn at(&mut self, share: f64) -> f64 {
        self.0.sort_by(f64::total_cmp);
        self.0[((self.0.len() - 1) as f64 * share).round() as usize]
    }
}

/// `limit` is the raw one, in microseconds, of the measuring machine.
pub fn tell(limit_name: &str, library: &str, threads: usize, what: &str, mut s: Samples, limit: f64) {
    let (middle, high, most) = (s.at(0.5), s.at(0.99), s.at(1.0));
    let verdict = if limit == 0.0 { "-" } else if high <= limit { "within" } else { "OVER" };
    println!("{limit_name}\t{library}\t{threads}\t{what}\t{middle:.2}\t{high:.2}\t{most:.2}\t{limit:.2}\t{verdict}\t{}", s.0.len());
}

fn timed<T>(s: &mut Samples, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = black_box(work());
    s.add(start.elapsed().as_nanos() as u64);
    out
}

pub fn all<P: Phys>(args: &[String]) {
    let threads: usize = args.first().and_then(|a| a.parse().ok()).unwrap_or(1);
    let only = args.get(1).map(String::as_str);
    let parts: [(&str, fn(usize)); 7] = [
        ("small", small_world::<P>),
        ("tried", tried_world::<P>),
        ("mid", mid_world::<P>),
        ("large", large_world::<P>),
        ("solo", solo::<P>),
        ("loose", loose::<P>),
        ("car", cars::<P>),
    ];
    for (name, run) in parts {
        if only.is_none_or(|o| o == name) {
            run(threads);
        }
    }
}

fn weigh<P: Phys>(sim: &Sim<P>) -> usize {
    let before = crate::held();
    let copy = sim.w.copy();
    let bytes = crate::held() - before;
    drop(copy);
    bytes
}

fn small_world<P: Phys>(threads: usize) {
    let mut sim = small::<P>(threads, DVec3::ZERO, false);
    for _ in 0..120 {
        sim.step();
    }
    let mut kept: Vec<_> = (0..9).map(|_| sim.copy()).collect();
    let (mut library, mut step, mut copy) = (Samples::new(), Samples::new(), Samples::new());
    for n in 0..3000 {
        let mut one = Samples::new();
        let mut took = Default::default();
        timed(&mut one, || {
            took = sim.step();
            timed(&mut copy, || sim.copy_into(&mut kept[n % 9]));
        });
        library.add(took.library);
        step.0.push(one.0[0]);
    }
    tell("L4", P::NAME, threads, "small: the library's step alone", library, 0.0);
    tell("L4", P::NAME, threads, "small: a step and its copy", step, 180.0);
    tell("L7", P::NAME, threads, "small: a copy", copy, 18.0);
    let (mut back, mut again) = (Samples::new(), Samples::new());
    for _ in 0..400 {
        // Eight steps, each copied; put back to the first; the eight again, then the present one.
        sim.copy_into(&mut kept[0]);
        for k in 1..9 {
            sim.step();
            sim.copy_into(&mut kept[k]);
        }
        timed(&mut again, || {
            timed(&mut back, || sim.restore(&kept[0]));
            for k in 1..9 {
                sim.step();
                sim.copy_into(&mut kept[k]);
            }
            sim.step();
            sim.copy_into(&mut kept[0]);
        });
    }
    tell("L11", P::NAME, threads, "small: put back", back, 30.0);
    tell("L5", P::NAME, threads, "small: put back, eight steps again and the present one, copied", again, 1750.0);
    println!("L16\t{}\t{threads}\tsmall: bytes of a copy, the library's, the game's\t{}\t{}", P::NAME, weigh(&sim), sim.state.bytes());
}

fn world<P: Phys>(mut sim: Sim<P>, threads: usize, name: &str, step_limit: (&str, f64), copy_limit: (&str, f64), back_limit: (&str, f64), steps: usize) {
    // The heaps fall and rest first.
    for _ in 0..90 {
        sim.step();
    }
    let (mut library, mut step, mut copy, mut back, mut own) = (Samples::new(), Samples::new(), Samples::new(), Samples::new(), Samples::new());
    for _ in 0..steps {
        let took = sim.step();
        library.add(took.library);
        step.add(took.whole);
    }
    let mut kept = sim.copy();
    let mut state = State::default();
    sim.state.copy_into(&mut state);
    for _ in 0..200 {
        sim.step();
        timed(&mut own, || sim.state.copy_into(&mut state));
        timed(&mut copy, || sim.copy_into(&mut kept));
        sim.step();
        timed(&mut back, || sim.restore(&kept));
    }
    let (mut lean, mut lean_back) = (Samples::new(), Samples::new());
    let leans = sim.w.lean(true);
    for _ in 0..if leans { 200 } else { 0 } {
        sim.step();
        timed(&mut lean, || sim.copy_into(&mut kept));
        sim.step();
        timed(&mut lean_back, || sim.restore(&kept));
    }
    sim.w.lean(false);
    let rate = |us: f64, bytes: usize| bytes as f64 / us / 1000.0;
    let (library_bytes, own_bytes) = (weigh(&sim), sim.state.bytes());
    let (middle, own_middle) = (copy.at(0.5), own.at(0.5));
    tell(step_limit.0, P::NAME, threads, &format!("{name}: the library's step alone"), library, 0.0);
    tell(step_limit.0, P::NAME, threads, &format!("{name}: a step"), step, step_limit.1);
    tell(copy_limit.0, P::NAME, threads, &format!("{name}: a copy"), copy, copy_limit.1);
    tell(copy_limit.0, P::NAME, threads, &format!("{name}: a copy of the game's state alone"), own, copy_limit.1);
    tell(back_limit.0, P::NAME, threads, &format!("{name}: put back"), back, back_limit.1);
    if leans {
        tell(copy_limit.0, P::NAME, threads, &format!("{name}: a copy without the bodies that never move"), lean, copy_limit.1);
        tell(back_limit.0, P::NAME, threads, &format!("{name}: that copy put back"), lean_back, back_limit.1);
    }
    println!("L17\t{}\t{threads}\t{name}: bytes of a copy, the library's, the game's; GB/s whole, the game's\t{library_bytes}\t{own_bytes}\t{:.1}\t{:.1}", P::NAME, rate(middle, library_bytes + own_bytes), rate(own_middle, own_bytes));
}

fn tried_world<P: Phys>(threads: usize) {
    world(tried::<P>(threads), threads, "tried", ("-", 0.0), ("L8", 60.0), ("-", 0.0), 600);
}
fn mid_world<P: Phys>(threads: usize) {
    world(mid::<P>(threads), threads, "mid", ("L3", 540.0), ("-", 0.0), ("-", 0.0), 1000);
}
fn large_world<P: Phys>(threads: usize) {
    world(large::<P>(threads), threads, "large", ("L1", 1330.0), ("L9", 480.0), ("L12", 15_000.0), 600);
}

fn solo<P: Phys>(threads: usize) {
    let mut sim = shooter::<P>(threads);
    for _ in 0..40 {
        sim.step();
    }
    let hero = sim.hero.unwrap();
    let mut solo = shooter::<P>(1);
    let others: Vec<u32> = sim.awake.iter().copied().filter(|&o| o != hero).collect();
    others.iter().for_each(|&o| solo.w.set_kind(o, Kind::Led));
    let mut whole = Samples::new();
    let mut seen = vec![(0..sim.w.given()).map(|id| sim.w.get(id).unwrap()).collect::<Vec<_>>()];
    for _ in 0..140 {
        whole.add(sim.step().whole);
        seen.push((0..sim.w.given()).map(|id| sim.w.get(id).unwrap()).collect());
    }
    for (name, near) in [("the 209 others led", f64::MAX), ("the others within 10 m led", 10.0)] {
        let mut s = Samples::new();
        for start in 0..120 {
            let led: Vec<u32> = others.iter().copied().filter(|&o| (seen[start][o as usize].p - seen[start][hero as usize].p).length() < near).collect();
            let from = Instant::now();
            for &o in &led {
                let b = seen[start][o as usize];
                solo.w.set_pose(o, b.p, b.q);
            }
            let b = seen[start][hero as usize];
            solo.w.set_pose(hero, b.p, b.q);
            solo.w.set_velocity(hero, b.lin, b.ang);
            for k in start..start + 13 {
                for &o in &led {
                    let b = seen[k + 1][o as usize];
                    solo.w.lead(o, b.p, b.q, DT as f32);
                }
                let b = solo.w.get(hero).unwrap();
                let walk = crate::sim::hero_walk(40 + k as u64);
                solo.w.set_velocity(hero, Vec3::new(walk.x, b.lin.y, walk.z), Vec3::ZERO);
                solo.w.step(DT as f32);
            }
            s.add(from.elapsed().as_nanos() as u64 / 13);
        }
        tell("L6", P::NAME, threads, &format!("one body again alone, a step of 13, {name}"), s, 54.0);
    }
    // The same by casts, without a step of the library: a walker over the map.
    let mut s = Samples::new();
    let mut walker = solo.w.walker(DVec3::new(0.0, 0.95, 0.0), 0.6, 0.3);
    for start in 0..120u64 {
        let from = Instant::now();
        for k in 0..13 {
            solo.w.walk(&mut walker, crate::sim::hero_walk(start * 13 + k), DT as f32);
        }
        s.add(from.elapsed().as_nanos() as u64 / 13);
    }
    tell("L6", P::NAME, threads, "a walker by casts alone, a step of 13", s, 54.0);
    tell("-", P::NAME, threads, "shooter: a whole step", whole, 0.0);
}

fn loose<P: Phys>(threads: usize) {
    for count in [250, 500, 1000] {
        let mut sim = rubble::<P>(threads, count);
        let mut s = Samples::new();
        for n in 0..500 {
            let start = Instant::now();
            sim.w.step(DT as f32);
            if n >= 90 {
                s.add(start.elapsed().as_nanos() as u64);
            }
        }
        let limit = if count == 1000 { 480.0 } else { 0.0 };
        tell("L13", P::NAME, threads, &format!("{count} loose bodies against 18,000 walls, a frame"), s, limit);
    }
}

fn cars<P: Phys>(threads: usize) {
    let mut w = P::new(64, threads, GRAVITY);
    w.add(&Desc { friction: 0.8, ..Desc::fixed(DVec3::ZERO) }, &track::<P>());
    w.settle();
    for (cars, rate, limit, name) in [(31, 7, 4.2, "L14"), (1, 17, 7.8, "L15")] {
        let mut all: Vec<Car> = (0..cars).map(|n| { let mut c = at_start(20.0); c.p.x += f64::from(n) * 3.0 - 45.0; c }).collect();
        let mut s = Samples::new();
        for step in 0..600 {
            let presses: Presses = Car::script(step);
            let from = Instant::now();
            for car in &mut all {
                car.drive(&w, &presses, DVec3::Y * -9.81, DT, rate);
            }
            s.add(from.elapsed().as_nanos() as u64);
        }
        assert!(all.iter().all(Car::finite));
        s.0.iter_mut().for_each(|x| *x /= f64::from(cars * rate as i32));
        tell(name, P::NAME, threads, &format!("{cars} cars, {rate} sub-steps, on the library's track: a sub-step of a car"), s, limit);
    }
    let mut fast = Fast::<P>::new(20.0, |_| {});
    let mut s = Samples::new();
    for step in 0..600 {
        let from = Instant::now();
        for _ in 0..17 {
            fast.sub_step(&Car::script(step), DT / 17.0);
        }
        s.add(from.elapsed().as_nanos() as u64 / 17);
    }
    tell("L15", P::NAME, threads, "a car in a faster world of the library: a sub-step", s, 7.8);
}
