//! The questions that the load of the machine does not change: does it hold, and is it the same?

use std::sync::atomic::{AtomicU32, Ordering};

use glam::{DQuat, DVec3, Quat, Vec3};

use crate::car::{ground, Car, HALF, InWorld, MASS, Presses};
use crate::person::Mood;
use crate::phys::{Desc, Kind, Phys};
use crate::sim::{DT, GRAVITY, Sim, at_start, drive, hill, large, mid, shooter, small, track};
use crate::state::draw;

const STEP: f32 = DT as f32;

fn say<P: Phys>(question: &str, yes: Option<bool>, figures: String) {
    let answer = match yes {
        Some(true) => "yes",
        Some(false) => "NO ",
        None => "-  ",
    };
    println!("{question:<4} {:<10} {answer} {figures}", P::NAME);
}

pub fn all<P: Phys>(only: &[String]) {
    let questions: [(&str, fn()); 14] = [
        ("q1", car_alone::<P>),
        ("q2", car_in_fast_world::<P>),
        ("q3", car_meets::<P>),
        ("q4", follows::<P>),
        ("q5", rises::<P>),
        ("q6", copies::<P>),
        ("q8", slowed::<P>),
        ("q9", slowed_struck::<P>),
        ("q10", held::<P>),
        ("q11", pulled::<P>),
        ("q12", alone_again::<P>),
        ("q13", loose_apart::<P>),
        ("q15", same::<P>),
        ("q16", rates::<P>),
    ];
    let more: [(&str, fn()); 3] = [("q19", flight::<P>), ("q20", truck::<P>), ("q22", far::<P>)];
    for (name, ask) in questions.into_iter().chain(more) {
        if only.is_empty() || only.iter().any(|o| o == name) {
            ask();
        }
    }
}

fn on_track<P: Phys>() -> P {
    let mut w = P::new(64, 1, GRAVITY);
    w.add(&Desc { friction: 0.8, ..Desc::fixed(DVec3::ZERO) }, &track::<P>());
    w.settle();
    w
}

/// The car's lap at a number of sub-steps a step: where it is at each step.
fn lap<P: Phys>(w: &P, rate: u32, steps: u64) -> (Vec<DVec3>, bool) {
    let mut car = at_start(20.0);
    let mut path = Vec::new();
    let mut sound = true;
    for step in 0..steps {
        car.drive(w, &Car::script(step), DVec3::Y * -9.81, DT, rate);
        sound &= car.finite() && car.p.y > hill(car.p.x, car.p.z) + 0.2;
        path.push(car.p);
    }
    (path, sound)
}

/// How many rays of a car lost a ground that was there, and found it when cast again.
pub static MISSED: AtomicU32 = AtomicU32::new(0);

fn apart(a: &[DVec3], b: &[DVec3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max)
}

fn car_alone<P: Phys>() {
    let w = on_track::<P>();
    MISSED.store(0, Ordering::Relaxed);
    let (reference, _) = lap(&w, 17 * 16, 600);
    say::<P>("Q1", None, format!("the reference, 16 times finer: {} rays lost, cast again, ends at {:.4?}", MISSED.load(Ordering::Relaxed), reference[599]));
    let length: f64 = reference.windows(2).map(|p| (p[1] - p[0]).length()).sum();
    // The same car on the same track, its rays cast by Rapier, which loses none.
    let (other, _) = lap(&on_track::<crate::single::World>(), 17 * 16, 600);
    for rate in [1, 4, 7, 16, 17, 34] {
        MISSED.store(0, Ordering::Relaxed);
        let (path, sound) = lap(&w, rate, 600);
        let missed = MISSED.load(Ordering::Relaxed);
        let error = apart(&path, &reference);
        let yes = (rate == 17).then_some(sound && error < 0.1);
        say::<P>("Q1", yes, format!("{rate} sub-steps, {}/s: {:.4} m from 16 times finer over {length:.0} m in 10 s, sound {sound}, {missed} rays lost, cast again; {:.4} m from Rapier's, 16 times finer", rate * 60, error, apart(&path, &other)));
    }
}

/// The car's body in a world of its own, stepped `rate` times faster, the library integrating it.
pub struct Fast<P: Phys> {
    pub w: P,
    pub car: Car,
    pub body: u32,
}

impl<P: Phys> Fast<P> {
    pub fn new(speed: f64, more: impl FnOnce(&mut P)) -> Self {
        let mut w = on_track::<P>();
        more(&mut w);
        let car = at_start(speed);
        w.settle();
        let body = w.add(&Desc { pull: 1.0, ..car.desc() }, &P::boxed(HALF));
        Self { w, car, body }
    }
    pub fn sub_step(&mut self, presses: &Presses, h: f64) {
        let Self { w, car, body } = self;
        let (force, torque) = {
            let mut ray = |from: DVec3, to: DVec3| ground(w, from, to, *body);
            car.road(presses, h, &mut ray)
        };
        w.push(*body, force.as_vec3(), torque.as_vec3());
        w.step(h as f32);
        self.read();
    }
    pub fn read(&mut self) {
        let b = self.w.get(self.body).expect("the car");
        self.car.p = b.p;
        self.car.q = b.q.as_dquat().normalize();
        self.car.v = b.lin.as_dvec3();
        self.car.w = b.ang.as_dvec3();
    }
}

fn car_in_fast_world<P: Phys>() {
    let w = on_track::<P>();
    MISSED.store(0, Ordering::Relaxed);
    let (reference, _) = lap(&w, 17 * 16, 600);
    say::<P>("Q1", None, format!("the reference, 16 times finer: {} rays lost, cast again, ends at {:.4?}", MISSED.load(Ordering::Relaxed), reference[599]));
    fn run<P: Phys>(rate: u32) -> (Vec<DVec3>, bool) {
        let mut fast = Fast::<P>::new(20.0, |_| {});
        let mut path = Vec::new();
        let mut sound = true;
        for step in 0..600 {
            for _ in 0..rate {
                fast.sub_step(&Car::script(step), DT / f64::from(rate));
            }
            sound &= fast.car.finite() && fast.car.p.y > hill(fast.car.p.x, fast.car.p.z) + 0.2;
            path.push(fast.car.p);
        }
        (path, sound)
    }
    MISSED.store(0, Ordering::Relaxed);
    let (finest, _) = run::<P>(17 * 16);
    say::<P>("Q2", None, format!("the finest run of the fast world: {} rays lost, cast again", MISSED.load(Ordering::Relaxed)));
    // Rapier's finest run in single precision drifts by its rounding: the same in double is the reference.
    let (exact, _) = run::<crate::double::World>(17 * 16);
    for rate in [17, 34, 68] {
        let (path, sound) = run::<P>(rate);
        let (own, twice, other) = (apart(&path, &finest), apart(&path, &exact), apart(&path, &reference));
        let judged = if P::NAME == "rapier" { twice } else { own };
        let yes = (rate == 17).then_some(sound && judged < 0.1);
        say::<P>("Q2", yes, format!("{rate} steps of the fast world: {own:.4} m from itself 16 times finer, {twice:.4} m from Rapier in double 16 times finer, {other:.4} m from the car's own code, sound {sound}"));
    }
}

fn car_meets<P: Phys>() {
    for (what, speed, wall) in [("83 m/s into a wall", 83.0, -200.0), ("20 m/s into crates", 20.0, 200.0)] {
        // The car's own code, its body told before each step.
        let mut sim = drive::<P>(1, speed, wall);
        let crates: Vec<u32> = sim.awake[..20].to_vec();
        let before: Vec<DVec3> = crates.iter().map(|&c| sim.w.get(c).unwrap().p).collect();
        let (mut farthest, mut fastest) = (f64::MIN, 0.0f64);
        for _ in 0..600 {
            sim.step();
            let car = &sim.car.as_ref().unwrap().car;
            farthest = farthest.max(car.p.z);
            fastest = fastest.max(car.v.length());
        }
        let moved = crates.iter().zip(&before).filter(|(c, p)| (sim.w.get(**c).unwrap().p - **p).length() > 0.5).count();
        let car = sim.car.as_ref().unwrap();
        let stopped = farthest < wall - 0.5;
        let yes = car.car.finite() && stopped && moved > 0 && fastest < speed + 40.0;
        say::<P>("Q3", Some(yes), format!("own code, {what}: farthest {farthest:.2} m, wall's face {:.1}; crates moved {moved}/20; struck by {:.1} m/s in a step; fastest {fastest:.1} m/s; at the end {:.2} m/s", wall - 0.5, car.struck, car.car.v.length()));

        // The faster world, the wall in both, the crates in the slow one.
        let mut slow = drive::<P>(1, speed, wall);
        slow.car = None;
        let body = *slow.awake.last().unwrap();
        let mut fast = Fast::<P>::new(speed, |w| {
            w.add(&Desc::fixed(DVec3::new(0.0, 5.0, wall)), &P::boxed(Vec3::new(40.0, 10.0, 0.5)));
        });
        let mut farthest = f64::MIN;
        for step in 0..600 {
            let (p, q) = (fast.car.p, fast.car.q);
            for _ in 0..17 {
                fast.sub_step(&Car::script(step), DT / 17.0);
            }
            let proxy = InWorld { car: fast.car, body, steps: 17, struck: 0.0 };
            let (v, w) = proxy.lead(&mut slow.w, p, q, DT);
            slow.step();
            let b = slow.w.get(body).unwrap();
            let (dv, dw) = (b.lin.as_dvec3() - v, b.ang.as_dvec3() - w);
            if dv.length() > 1e-3 || dw.length() > 1e-3 {
                fast.w.set_pose(fast.body, b.p, b.q);
                fast.w.set_velocity(fast.body, (fast.car.v + dv).as_vec3(), (fast.car.w + dw).as_vec3());
            }
            fast.read();
            farthest = farthest.max(fast.car.p.z);
        }
        let moved = crates.iter().zip(&before).filter(|(c, p)| (slow.w.get(**c).unwrap().p - **p).length() > 0.5).count();
        let yes = fast.car.finite() && farthest < wall - 0.5 && moved > 0;
        say::<P>("Q3", Some(yes), format!("faster world, {what}: farthest {farthest:.2} m; crates moved {moved}/20; at the end {:.2} m/s", fast.car.v.length()));
    }
}

fn follows<P: Phys>() {
    let mut sim = small::<P>(1, DVec3::ZERO, false);
    let (mut within, mut worst, mut open, mut all) = (0, (0.0f64, 0.0f64), 0.0f64, 0);
    for _ in 0..600 {
        sim.step();
        for person in &sim.people {
            let far = person.worst(&sim.w, sim.step, STEP);
            within += u32::from(far.0 < 0.05 && far.1 < 10.0);
            worst = (worst.0.max(far.0), worst.1.max(far.1));
            open = open.max(person.open(&sim.w));
            all += 1;
        }
    }
    let share = f64::from(within) / f64::from(all);
    say::<P>("Q4", Some(share >= 0.95), format!("{:.1} % of steps within 5 cm and 10°; worst part {:.3} m, {:.1}°; joints open by {:.4} m at most", 100.0 * share, worst.0, worst.1, open));
}

fn rises<P: Phys>() {
    let mut sim = small::<P>(1, DVec3::ZERO, true);
    let (mut thrown, mut up, mut open, mut fast) = (0.0f64, None, 0.0f64, 0.0f32);
    for _ in 0..600 {
        sim.step();
        let person = &sim.people[0];
        let far = person.worst(&sim.w, sim.step, STEP);
        if person.struck_at.is_some() && person.rose_at.is_none() {
            thrown = thrown.max(far.0);
        }
        if let Some(rose) = person.rose_at {
            if up.is_none() && person.mood == Mood::Follows && far.0 < 0.05 && far.1 < 10.0 {
                up = Some(sim.step - rose);
            }
            if up.is_some() {
                open = open.max(person.open(&sim.w));
            }
        }
        fast = person.parts.iter().map(|&p| sim.w.get(p).unwrap().lin.length()).fold(fast, f32::max);
    }
    let person = &sim.people[0];
    let after = up.map(|u| u as f64 / 60.0);
    let yes = thrown > 0.1 && after.is_some_and(|a| a <= 2.0) && open < 0.02 && fast < 50.0;
    say::<P>("Q5", Some(yes), format!("struck at step {:?}, thrown {thrown:.2} m from the clip, rises at {:?}, on the clip again {after:?} s after; joints open by {open:.4} m once up; fastest part {fast:.1} m/s", person.struck_at, person.rose_at));
}

type Scene<P> = (&'static str, fn(usize) -> Sim<P>);

fn scenes<P: Phys>() -> [Scene<P>; 6] {
    [
        ("small, jointed bodies struck", |t| small(t, DVec3::ZERO, true)),
        ("shooter", shooter),
        ("mid, 5,000 bodies", mid),
        ("large, 20,000 bodies", large),
        ("car among crates", |t| drive(t, 20.0, 200.0)),
        ("car into a wall", |t| drive(t, 83.0, -200.0)),
    ]
}

fn copies<P: Phys>() {
    for (name, make) in scenes::<P>() {
        for (at, lean) in [(30u64, false), (125, false), (125, true)] {
            let added = |sim: &mut Sim<P>| {
                let desc = Desc::loose(DVec3::new(0.3, 3.0, 0.2), 5.0);
                sim.adds = vec![(at + 2, desc, P::boxed(Vec3::splat(0.25)))];
            };
            let mut sim = make(1);
            for _ in 0..at {
                sim.step();
            }
            if sim.w.lean(lean) != lean && lean {
                continue;
            }
            let copy = sim.copy();
            let start = sim.hash();
            added(&mut sim);
            let first: Vec<u64> = (0..8).map(|_| { sim.step(); sim.hash() }).collect();
            sim.restore(&copy);
            let put_back = sim.hash() == start;
            let again: Vec<u64> = (0..8).map(|_| { sim.step(); sim.hash() }).collect();
            sim.restore(&copy);
            sim.adds.clear();
            let without: Vec<u64> = (0..60).map(|_| { sim.step(); sim.hash() }).collect();
            let mut pure = make(1);
            for _ in 0..at {
                pure.step();
            }
            let never: Vec<u64> = (0..60).map(|_| { pure.step(); pure.hash() }).collect();
            let parts = [("put back", put_back), ("eight again", first == again)];
            let lost = without.iter().zip(&never).position(|(a, b)| a != b);
            let yes = parts.iter().all(|p| p.1) && lost.is_none();
            say::<P>("Q6", Some(yes), format!("{name}, copied at {at}{}: {parts:?}; without the body added, the same as never: {}", if lean { ", the bodies that never move left out" } else { "" }, lost.map_or("60 steps of 60".into(), |n| format!("parts at step {} of 60", n + 1))));
        }
    }
}

const SLOW: f32 = 0.2;

fn slowed<P: Phys>() {
    let scenes: [(&str, Desc, bool); 3] = [
        ("falls and bounces", Desc { restitution: 0.5, lin: Vec3::new(2.0, 3.0, 0.0), ..Desc::loose(DVec3::new(0.0, 2.0, 0.0), 2.0) }, true),
        ("slides", Desc { friction: 0.4, lin: Vec3::new(5.0, 0.0, 0.0), ..Desc::loose(DVec3::new(0.0, 0.25, 0.0), 2.0) }, false),
        ("tumbles", Desc { friction: 0.5, lin: Vec3::new(3.0, 0.0, 0.0), ang: Vec3::new(1.0, 2.0, -4.0), ..Desc::loose(DVec3::new(0.0, 1.5, 0.0), 2.0) }, false),
    ];
    let world = || {
        let mut w = P::new(64, 1, GRAVITY);
        w.add(&Desc { restitution: 0.5, friction: 0.5, ..Desc::fixed(DVec3::new(0.0, -1.0, 0.0)) }, &P::boxed(Vec3::new(50.0, 1.0, 50.0)));
        w
    };
    for (name, desc, ball) in scenes {
        let shape = if ball { P::ball(0.25) } else { P::boxed(Vec3::splat(0.25)) };
        let steps = 90;
        let mut w = world();
        let id = w.add(&desc, &shape);
        let full: Vec<DVec3> = (0..steps).map(|_| { w.step(STEP); w.get(id).unwrap().p }).collect();

        // One step in five: held still between, its speed kept aside.
        let mut w = world();
        let id = w.add(&desc, &shape);
        let (mut lin, mut ang) = (desc.lin, desc.ang);
        let mut far = 0.0f64;
        for step in 0..steps * 5 {
            if step % 5 == 0 {
                w.set_kind(id, Kind::Loose);
                w.set_velocity(id, lin, ang);
            }
            w.step(STEP);
            if step % 5 == 0 {
                let b = w.get(id).unwrap();
                (lin, ang) = (b.lin, b.ang);
                far = far.max((b.p - full[step / 5]).length());
                w.set_kind(id, Kind::Fixed);
            }
        }
        say::<P>("Q8", Some(far < 0.01), format!("{name}, one step in five: {far:.4} m from the body at full speed, at most, over 1.5 s of its time"));

        // Its speed a fifth, its pull a twenty-fifth.
        let mut w = world();
        let id = w.add(&Desc { lin: desc.lin * SLOW, ang: desc.ang * SLOW, pull: SLOW * SLOW, ..desc }, &shape);
        let mut far = 0.0f64;
        for step in 0..steps * 5 {
            w.step(STEP);
            if step % 5 == 4 {
                far = far.max((w.get(id).unwrap().p - full[step / 5]).length());
            }
        }
        say::<P>("Q8", Some(far < 0.01), format!("{name}, speed and pull written smaller: {far:.4} m"));
    }
}

fn slowed_struck<P: Phys>() {
    // The slow body goes at 3 m/s of its own time towards a fast one at 10 m/s.
    let strike = |slow: bool, way: usize, offset: usize| {
        let mut w = P::new(16, 1, Vec3::ZERO);
        let shape = P::ball(0.3);
        let k = if slow && way > 0 { SLOW } else { 1.0 };
        let mass = if slow && way == 2 { 2.0 / SLOW } else { 2.0 };
        let a = w.add(&Desc { lin: Vec3::X * -3.0 * k, restitution: 0.3, ..Desc::loose(DVec3::X * (2.0 + 0.02 * offset as f64), mass) }, &shape);
        let b = w.add(&Desc { lin: Vec3::X * 10.0, restitution: 0.3, fast: true, ..Desc::loose(DVec3::ZERO, 2.0) }, &shape);
        let mut kept = Vec3::X * -3.0;
        for step in 0..60 {
            if slow && way == 0 {
                if step % 5 == 0 {
                    w.set_kind(a, Kind::Loose);
                    w.set_velocity(a, kept, Vec3::ZERO);
                }
                w.step(STEP);
                if step % 5 == 0 {
                    kept = w.get(a).unwrap().lin;
                    w.set_kind(a, Kind::Fixed);
                }
            } else {
                w.step(STEP);
            }
        }
        let own = if slow && way == 0 { kept.x } else { w.get(a).unwrap().lin.x / k };
        (own, w.get(b).unwrap().lin.x, w.get(a).unwrap().lin.x, mass)
    };
    let (own, fast, ..) = strike(false, 0, 0);
    say::<P>("Q9", None, format!("both at full speed: the struck one goes at {own:.2} m/s, the other at {fast:.2}"));
    for (way, name) in ["one step in five", "speed written smaller", "speed smaller, mass five times larger"].into_iter().enumerate() {
        // The moment of the blow within the five steps changes what the first way gives.
        let all: Vec<_> = (0..8).map(|offset| strike(true, way, offset)).collect();
        let momentum = |&(own, fast, seen, mass): &(f32, f32, f32, f32)| if way == 0 { 2.0 * own + 2.0 * fast } else { mass * seen + 2.0 * fast };
        let before = if way == 0 { 14.0 } else { all[0].3 * -3.0 * SLOW + 20.0 };
        let lost = all.iter().map(|r| ((momentum(r) - before) / before).abs()).fold(0.0, f32::max);
        let wrong = all.iter().map(|r| ((r.0 - own) / own).abs()).fold(0.0, f32::max);
        let of = |f: fn(&(f32, f32, f32, f32)) -> f32| (all.iter().map(f).fold(f32::MAX, f32::min), all.iter().map(f).fold(f32::MIN, f32::max));
        let (o, f) = (of(|r| r.0), of(|r| r.1));
        say::<P>("Q9", Some(lost < 0.05 && wrong < 0.05), format!("{name}: the slow one goes at {:.2} to {:.2} m/s of its time, the fast one at {:.2} to {:.2}; momentum off by {:.0} % at most, the slow one's speed by {:.0} %", o.0, o.1, f.0, f.1, 100.0 * lost, 100.0 * wrong));
    }
}

fn held<P: Phys>() {
    const HELD: u64 = 6;
    let world = || {
        let mut w = P::new(64, 1, GRAVITY);
        w.add(&Desc::fixed(DVec3::new(0.0, -1.0, 0.0)), &P::boxed(Vec3::new(50.0, 1.0, 50.0)));
        let pair = [
            w.add(&Desc { lin: Vec3::X * 6.0, restitution: 0.2, ..Desc::loose(DVec3::new(0.0, 1.2, 0.0), 3.0) }, &P::boxed(Vec3::new(0.3, 0.4, 0.3))),
            w.add(&Desc { lin: Vec3::X * -1.0, restitution: 0.2, ..Desc::loose(DVec3::new(1.8, 1.25, 0.1), 5.0) }, &P::boxed(Vec3::new(0.35, 0.3, 0.3))),
        ];
        let others: Vec<u32> = (0..10).map(|n| w.add(&Desc::loose(DVec3::new(10.0, 0.4 + 0.6 * f64::from(n), 0.05 * f64::from(n)), 2.0), &P::boxed(Vec3::splat(0.25)))).collect();
        (w, pair, others)
    };
    // The step of the blow: the first at which the first body slows along x.
    let (mut w, pair, _) = world();
    let mut blow = 0;
    while w.get(pair[0]).unwrap().lin.x > 5.9 {
        w.step(STEP);
        blow += 1;
    }
    let steps = 90;
    let run = |way: usize| {
        let (mut w, pair, others) = world();
        let (mut path, mut rest) = (Vec::new(), Vec::new());
        let mut kept = Vec::new();
        for step in 0..steps + HELD {
            let hold = way > 0 && (blow..blow + HELD).contains(&step);
            if way > 0 && step == blow {
                kept = pair.map(|p| w.get(p).unwrap()).to_vec();
                for p in pair {
                    match way {
                        1 => w.set_kind(p, Kind::Fixed),
                        _ => w.set_pull(p, 0.0),
                    }
                }
            }
            if hold && way == 2 {
                pair.iter().for_each(|&p| w.set_velocity(p, Vec3::ZERO, Vec3::ZERO));
            }
            if way > 0 && step == blow + HELD {
                for (p, k) in pair.into_iter().zip(&kept) {
                    match way {
                        1 => w.set_kind(p, Kind::Loose),
                        _ => {
                            w.set_pull(p, 1.0);
                            w.set_pose(p, k.p, k.q);
                        }
                    }
                    w.set_velocity(p, k.lin, k.ang);
                }
            }
            w.step(STEP);
            if !hold {
                path.push(pair.map(|p| w.get(p).unwrap()));
            }
            rest.push(others.iter().map(|&o| w.get(o).unwrap()).collect::<Vec<_>>());
        }
        (path, rest)
    };
    let (free, rest) = run(0);
    for (way, name) in [(1, "made fixed"), (2, "speed and pull at 0, then put back")] {
        let (path, others) = run(way);
        let same = path.iter().zip(&free).take_while(|(a, b)| a == b).count();
        let far = path.iter().zip(&free).flat_map(|(a, b)| [(a[0].p - b[0].p).length(), (a[1].p - b[1].p).length()]).fold(0.0, f64::max);
        let quiet = others.iter().zip(&rest).all(|(a, b)| a == b);
        let yes = same >= free.len().min(path.len()) && quiet;
        say::<P>("Q10", Some(yes), format!("{name} at step {blow} for {HELD}: the same bits for {} steps after the blow of {}, then {far:.4} m apart at most; the others undisturbed {quiet}", same as u64 - blow, steps - blow));
    }
}

fn pulled<P: Phys>() {
    let world = |own: bool| {
        let mut w = P::new(64, 1, GRAVITY);
        w.add(&Desc::fixed(DVec3::new(0.0, -1.0, 0.0)), &P::boxed(Vec3::new(50.0, 1.0, 50.0)));
        let shape = P::boxed(Vec3::splat(0.25));
        let others: Vec<u32> = (0..10).map(|n| w.add(&Desc::loose(DVec3::new(10.0, 0.4 + 0.6 * f64::from(n), 0.05 * f64::from(n)), 2.0), &shape)).collect();
        let a = w.add(&Desc { lin: Vec3::Y * 6.0, pull: 1.0, ..Desc::loose(DVec3::new(0.0, 1.0, 0.0), 3.0) }, &shape);
        // Its "down" is along x: no pull of the world's, a force of its own.
        let b = w.add(&Desc { pull: 0.0, ..Desc::loose(DVec3::new(0.0, 8.0, -5.0), 3.0) }, &shape);
        let (mut path, mut rest) = (Vec::new(), Vec::new());
        for step in 0..90 {
            if own && step == 30 {
                w.set_pull(a, 0.1);
            }
            if own {
                w.push(b, Vec3::X * 3.0 * 9.81, Vec3::ZERO);
            }
            w.step(STEP);
            path.push([w.get(a).unwrap(), w.get(b).unwrap()]);
            rest.push(others.iter().map(|&o| w.get(o).unwrap()).collect::<Vec<_>>());
        }
        (path, rest)
    };
    let (path, rest) = world(true);
    let (_, plain) = world(false);
    // From step 30 on, 60 steps under a tenth of the pull.
    let from = path[29][0];
    let (mut exact, mut stepped, mut aside) = (0.0f64, 0.0f64, 0.0f64);
    for n in 1..=60u32 {
        let t = f64::from(n) * DT;
        let y = path[29 + n as usize][0].p.y - from.p.y;
        let v = f64::from(from.lin.y);
        exact = exact.max((y - (v * t - 0.5 * 0.981 * t * t)).abs());
        stepped = stepped.max((y - (v * t - 0.5 * 0.981 * t * (t + DT))).abs());
    }
    for (n, p) in path.iter().enumerate() {
        let t = (n + 1) as f64 * DT;
        aside = aside.max((p[1].p.x - 0.5 * 9.81 * t * t).abs());
    }
    let quiet = rest == plain;
    say::<P>("Q11", Some(exact < 0.01 && aside < 0.01 && quiet), format!("a tenth of the pull for 60 steps: {exact:.4} m from the closed form, {stepped:.4} m from the same sum made by whole steps; a \"down\" of its own along x, 1.5 s at full pull: {aside:.4} m; the others undisturbed {quiet}"));
}

fn alone_again<P: Phys>() {
    let mut sim = shooter::<P>(1);
    for _ in 0..40 {
        sim.step();
    }
    let hero = sim.hero.unwrap();
    // A world of the map and of the player's body, the others led.
    let mut solo = shooter::<P>(1);
    let others: Vec<u32> = sim.awake.iter().copied().filter(|&o| o != hero).collect();
    others.iter().for_each(|&o| solo.w.set_kind(o, Kind::Led));
    let mut seen: Vec<Vec<crate::phys::Body>> = Vec::new();
    let (mut same, mut near, mut worst, mut worst_near, mut runs, mut touched) = (0, 0, 0.0f64, 0.0f64, 0, 0);
    let read = |sim: &Sim<P>| (0..sim.w.given()).filter_map(|id| sim.w.get(id)).collect::<Vec<_>>();
    seen.push(read(&sim));
    for _ in 0..3913 {
        sim.step();
        seen.push(read(&sim));
    }
    for start in (0..3900).step_by(13) {
        for &o in &others {
            let b = seen[start][o as usize];
            solo.w.set_pose(o, b.p, b.q);
        }
        let b = seen[start][hero as usize];
        solo.w.set_pose(hero, b.p, b.q);
        solo.w.set_velocity(hero, b.lin, b.ang);
        let mut touch = false;
        let mut far = 0.0f64;
        let mut bits = true;
        for k in start..start + 13 {
            for &o in &others {
                let b = seen[k + 1][o as usize];
                solo.w.lead(o, b.p, b.q, STEP);
                touch |= (b.p - seen[k][hero as usize].p).length() < 0.62 + if (hero + 1..hero + 10).contains(&o) { 0.6 } else { 0.05 };
            }
            let b = solo.w.get(hero).unwrap();
            let walk = crate::sim::hero_walk(40 + k as u64);
            solo.w.set_velocity(hero, Vec3::new(walk.x, b.lin.y, walk.z), Vec3::ZERO);
            solo.w.step(STEP);
            let (a, b) = (solo.w.get(hero).unwrap(), seen[k + 1][hero as usize]);
            far = far.max((a.p - b.p).length());
            bits &= a == b;
        }
        runs += 1;
        if touch {
            touched += 1;
            near += u32::from(far < 0.05);
            worst_near = worst_near.max(far);
        } else {
            same += u32::from(bits);
            worst = worst.max(far);
        }
    }
    let clear = runs - touched;
    say::<P>("Q12", Some(same == clear && near == touched), format!("13 steps again, {runs} times: touching nobody, the same bits {same}/{clear}, {worst:.5} m off at most; something within reach, under 5 cm {near}/{touched}, {worst_near:.4} m at most"));
}

/// Loose bodies for the image alone, in a world of their own against the same walls.
pub fn rubble<P: Phys>(threads: usize, count: usize) -> Sim<P> {
    crate::sim::heaps_in_street(threads, 18_000, count)
}

fn loose_apart<P: Phys>() {
    let mut alone = mid::<P>(1);
    let mut beside = mid::<P>(1);
    let mut loose = rubble::<P>(1, 500);
    let mut same = true;
    for step in 0..120u64 {
        alone.step();
        beside.step();
        // Fewer of them on a lesser tier, and at another rate.
        if step % 2 == 0 {
            loose.w.step(STEP * 2.0);
        }
        same &= alone.hash() == beside.hash();
    }
    say::<P>("Q13", Some(same), format!("120 steps, the main world's hash with 500 loose bodies beside it and without: the same {same}"));
    // The shapes are shared; what each world holds of a wall itself is told.
    let walls = |count: usize| {
        let before = crate::heap();
        let mut w = P::new(20_000, 1, GRAVITY);
        crate::sim::street(&mut w, count);
        w.settle();
        crate::heap() - before
    };
    let (none, all) = (walls(5), walls(18_000));
    say::<P>("Q13", None, format!("18,000 walls again in a second world, their shapes shared: {:.1} MB, over the {:.1} MB of a world without them", (all - none) as f64 / 1e6, none as f64 / 1e6));
}

fn same<P: Phys>() {
    let steps = 600;
    for (name, make) in scenes::<P>() {
        let steps = if name.starts_with("large") { steps / 2 } else { steps };
        let run = |threads: usize| {
            let mut sim = make(threads);
            (0..steps).map(|_| { sim.step(); sim.hash() }).collect::<Vec<u64>>()
        };
        let one = run(1);
        let mut parts = Vec::new();
        for threads in [1, 2, 4, 8, 16] {
            let many = run(threads);
            parts.push((threads, one.iter().zip(&many).position(|(a, b)| a != b)));
        }
        let yes = parts.iter().all(|p| p.1.is_none());
        say::<P>("Q15", Some(yes), format!("{name}, {steps} steps, one thread against each count, the step at which they part: {parts:?}; last hash {:016x}", one.last().unwrap()));
    }
}

/// Frames of a rate over a simulation: whole nanoseconds, as the engine's host counts them, eight
/// steps a frame at most; the image read between two steps, as a game draws.
fn frames<P: Phys>(sim: &mut Sim<P>, frame_ns: impl Fn(u64) -> u64, steps: u64, mut on_step: impl FnMut(&mut Sim<P>, u64)) -> Vec<u64> {
    const STEP_NS: u64 = 16_666_667;
    let (mut now, mut done, mut hashes, mut shown) = (0u64, 0u64, Vec::new(), 0.0);
    let mut frame = 0;
    while done < steps {
        now += frame_ns(frame);
        frame += 1;
        while (done + 1) * STEP_NS <= now && done < steps {
            on_step(sim, now);
            sim.step();
            done += 1;
            hashes.push(sim.hash());
        }
        shown += sim.w.get(sim.awake[0]).map_or(0.0, |b| b.p.y);
    }
    assert!(shown.is_finite());
    hashes
}

fn rates<P: Phys>() {
    // Uneven frames: between 2 and 30 ms.
    let uneven = |n: u64| 2_000_000 + (28_000_000.0 * draw(5, n, 0)) as u64;
    for (name, make) in scenes::<P>() {
        if name.starts_with("large") {
            continue;
        }
        let steps = 600;
        let slow = frames(&mut make(1), |_| 25_000_000, steps, |_, _| {});
        let fast = frames(&mut make(4), |_| 4_166_667, steps, |_, _| {});
        let odd = frames(&mut make(1), uneven, steps, |_, _| {});
        say::<P>("Q16", Some(slow == fast && slow == odd), format!("{name}, {steps} steps at 40 and at 240 frames a second: the same {}; with uneven frames: the same {}", slow == fast, slow == odd));
    }
    // Presses read when a frame falls: one a third of a second, each taken by the first step run
    // after it.
    let press = |frame: u64| {
        let mut taken = Vec::new();
        let mut next = 0u64;
        let mut sim = shooter::<P>(1);
        let mut step = 0;
        let hashes = frames(&mut sim, |_| frame, 300, |sim, now| {
            while next * 333_000_000 + 5_000_000 <= now {
                let hero = sim.hero.unwrap();
                let b = sim.w.get(hero).unwrap();
                sim.w.set_velocity(hero, b.lin + Vec3::Y * 4.0, Vec3::ZERO);
                taken.push(step);
                next += 1;
            }
            step += 1;
        });
        (hashes, taken)
    };
    let (slow, fast) = (press(25_000_000), press(4_166_667));
    let parts = slow.0.iter().zip(&fast.0).position(|(a, b)| a != b);
    let moved = slow.1.iter().zip(&fast.1).filter(|(a, b)| a != b).count();
    say::<P>("Q16", None, format!("the same presses in time, read when a frame falls: {moved} of {} taken at another step; the hashes part at step {parts:?}", slow.1.len()));
}

fn flight<P: Phys>() {
    for (name, pull, at) in [("no pull", 0.0f32, 0.0), ("under a full pull", 1.0, 0.0), ("no pull, 6,400 km from the origin", 0.0, 6.4e6)] {
        let mut w = P::new(16, 1, GRAVITY);
        let from = DVec3::new(at, 0.0, 0.0);
        let ship = w.add(&Desc { lin: Vec3::new(3000.7, 10.3, 7.1), pull, ..Desc::loose(from, 20_000.0) }, &P::boxed(Vec3::new(8.0, 2.0, 5.0)));
        let (mut far, mut stepped) = (0.0f64, 0.0f64);
        for n in 1..=600 {
            w.step(STEP);
            let t = f64::from(n) * f64::from(STEP);
            let p = w.get(ship).unwrap().p;
            let g = 9.81 * f64::from(pull);
            let along = from + Vec3::new(3000.7, 10.3, 7.1).as_dvec3() * t;
            far = far.max((p - along - DVec3::Y * (-0.5 * g * t * t)).length());
            stepped = stepped.max((p - along - DVec3::Y * (-0.5 * g * t * (t + DT))).length());
        }
        say::<P>("Q19", Some(far < 0.01), format!("3,000 m/s for 10 s, {name}: {far:.4} m from the closed form, {stepped:.4} m from the same sum made by whole steps"));
    }
    for swept in [false, true] {
        let mut through = 0;
        for n in 0..50 {
            let mut w = P::new(16, 1, Vec3::ZERO);
            w.add(&Desc::fixed(DVec3::X * 100.5), &P::boxed(Vec3::new(0.5, 50.0, 50.0)));
            let ship = w.add(&Desc { lin: Vec3::X * 300.0, fast: swept, ..Desc::loose(DVec3::X * (0.1 * f64::from(n)), 500.0) }, &P::boxed(Vec3::new(1.0, 0.5, 1.0)));
            for _ in 0..60 {
                w.step(STEP);
            }
            through += u32::from(w.get(ship).unwrap().p.x > 101.0);
        }
        say::<P>("Q19", swept.then_some(through == 0), format!("a wall 1 m thick at 300 m/s, 50 starts, swept {swept}: {through} pass through"));
    }
}

fn truck<P: Phys>() {
    // Away at 3 m/s², a turn, the brakes; the middle of its bed over the ground.
    let path = |step: u64| {
        let (mut p, mut a, mut v) = (DVec3::ZERO, 0.0f64, 0.0f64);
        for n in 0..step {
            let t = n as f64 * DT;
            v = (v + if t < 4.0 { 3.0 } else if t < 7.5 { 0.0 } else { -6.0 } * DT).max(0.0);
            a += if (3.0..7.0).contains(&t) { 0.5 } else { 0.0 } * DT;
            p += DVec3::new(a.sin(), 0.0, a.cos()) * v * DT;
        }
        (p + DVec3::Y * 1.0, Quat::from_rotation_y(a as f32))
    };
    let ride = |moves: bool, walks: bool| {
        let mut w = P::new(16, 1, GRAVITY);
        w.add(&Desc::fixed(DVec3::new(0.0, -1.0, 0.0)), &P::boxed(Vec3::new(500.0, 1.0, 500.0)));
        let bed = w.add(&Desc::led(path(0).0), &P::boxed(Vec3::new(1.5, 0.2, 4.0)));
        let mut walker = w.walker(DVec3::new(0.0, 1.2 + 0.9 + 0.02, -1.0), 0.6, 0.3);
        let mut slid = 0.0f64;
        let mut first = None;
        let mut within = DVec3::ZERO;
        for step in 0..600 {
            let (p, q) = path(if moves { step + 1 } else { 0 });
            w.lead(bed, p, q, STEP);
            if !P::WALKS_FIRST {
                w.step(STEP);
            }
            // Three metres along the bed, from the second to the fifth second.
            let own = if walks && (60..240).contains(&step) { Vec3::Z } else { Vec3::ZERO };
            w.walk(&mut walker, q * own, STEP);
            if P::WALKS_FIRST {
                w.step(STEP);
            }
            let b = w.get(bed).unwrap();
            within = b.q.as_dquat().normalize().inverse() * (w.walker_at(&walker) - b.p);
            if step == 20 {
                first = Some(within);
            }
            if let Some(first) = first {
                slid = slid.max(((within - first) * DVec3::new(1.0, 0.0, 1.0)).length());
            }
        }
        (slid, within)
    };
    let (slid, _) = ride(true, false);
    say::<P>("Q20", Some(slid < 0.01), format!("standing on a truck that starts, turns and brakes: slides by {slid:.4} m at most in 10 s"));
    let (_, moving) = ride(true, true);
    let (_, still) = ride(false, true);
    let off = ((moving - still) * DVec3::new(1.0, 0.0, 1.0)).length();
    say::<P>("Q20", Some(off < 0.05), format!("three metres walked along its bed: {off:.4} m from the same walk in a truck at rest; it ends {:.3} m along it there, {:.3} m here", still.z, moving.z));
}

fn far<P: Phys>() {
    let run = |at: DVec3| {
        let mut sim = small::<P>(1, at, false);
        (0..60)
            .map(|_| {
                sim.step();
                sim.awake.iter().map(|&id| sim.w.get(id).unwrap().p - at).collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let near = run(DVec3::ZERO);
    for (name, at) in [("10 km", 1e4), ("1,000 km", 1e6), ("10 million km", 1e10)] {
        let there = run(DVec3::new(at, 0.0, at));
        let far = near.iter().flatten().zip(there.iter().flatten()).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
        let jointed = near.iter().zip(&there).flat_map(|(a, b)| a[..28].iter().zip(&b[..28])).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
        say::<P>("Q22", Some(far < 0.001), format!("the small world at {name} from the origin, 60 steps: {far:.6} m from itself at the origin at most, its jointed bodies {jointed:.6} m"));
    }
    // Three places say little of a heap that a rounding tips: a hundred more, at no round number.
    let places = 100;
    let (mut heaps, mut jointed) = (Vec::new(), 0.0f64);
    for n in 0..places {
        let at = 10f64.powf(6.0 * (f64::from(n) + 0.37) / f64::from(places));
        let there = run(DVec3::new(at, 0.0, at * 0.71));
        let far = |from: usize, to: usize| near.iter().zip(&there).flat_map(|(a, b)| a[from..to].iter().zip(&b[from..to])).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
        heaps.push(far(28, near[0].len()));
        jointed = jointed.max(far(0, 28));
    }
    let over = heaps.iter().filter(|&&far| far >= 0.001).count();
    let worst = heaps.iter().copied().fold(0.0, f64::max);
    say::<P>("Q22", Some(jointed < 0.001), format!("at {places} places from 1 m to 1,000 km: the jointed bodies {jointed:.6} m from themselves at most"));
    say::<P>("Q22", Some(over == 0), format!("at {places} places from 1 m to 1,000 km: the loose heap over 1 mm at {over} of them, {worst:.6} m at most"));
    let _ = (MASS, DQuat::IDENTITY);
}
