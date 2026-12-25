//! A world of a million things, as management asks: no physics, dense arrays, 128 bytes a thing, one
//! system run on one thread or on every core, its changes deferred and merged in a fixed order.

use std::time::Instant;

use crate::phys::Hash;
use crate::state::{Place, draw, mix};
use crate::time::{Samples, tell};

const THINGS: usize = 1_000_000;
const MOVERS: usize = 100_000;
/// Things to a block, whose change is marked whole; and to a task.
const BLOCK: usize = 64;
const TASK: usize = 4096;

#[derive(Clone)]
struct Columns {
    places: Vec<Place>,
    speeds: Vec<[f32; 6]>,
    needs: Vec<[f32; 4]>,
    facts: Vec<[u32; 12]>,
}

pub struct Million {
    now: Columns,
    step: u64,
    /// The step at which each block of each column last changed.
    marks: [Vec<u64>; 4],
    /// How many steps between two looks at a thing.
    turn: usize,
    /// Whether the things that move lie side by side.
    grouped: bool,
}

/// Shares the work of `count` tasks on `threads` threads and gives what each one deferred, in the
/// order of the tasks, whoever ran them.
fn tasks<T: Send>(threads: usize, count: usize, work: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    if threads == 0 {
        // The engine's own pool, on every thread of the machine.
        // It takes work that borrows nothing, so that a system cannot borrow the world there: a
        // question for M7.0c, stepped over here.
        let mut out: Vec<Option<T>> = (0..count).map(|_| None).collect();
        let slots = shared(&mut out);
        // SAFETY: each task writes its own slot.
        let one = |n: usize| unsafe { slots.slice(n, n + 1) }[0] = Some(work(n));
        let one: &(dyn Fn(usize) + Sync) = &one;
        // SAFETY: `map` returns once every item is computed, so that nothing outlives the borrow.
        let one: &'static (dyn Fn(usize) + Sync) = unsafe { std::mem::transmute(one) };
        slime_tasks::map(slime_tasks::Priority::Frame, count, one);
        return out.into_iter().map(|t| t.expect("computed")).collect();
    }
    if threads == 1 {
        return (0..count).map(work).collect();
    }
    use rayon::prelude::*;
    crate::pool(threads).install(|| (0..count).into_par_iter().map(work).collect())
}

/// A column written by many tasks, each its own range.
struct Shared<T>(*mut T, usize);
// SAFETY: each task takes a range that no other takes.
unsafe impl<T: Send> Sync for Shared<T> {}
impl<T> Shared<T> {
    /// # Safety
    /// No two live slices may overlap.
    #[allow(clippy::mut_from_ref)]
    unsafe fn slice(&self, from: usize, to: usize) -> &mut [T] {
        assert!(from <= to && to <= self.1);
        unsafe { std::slice::from_raw_parts_mut(self.0.add(from), to - from) }
    }
}
fn shared<T>(v: &mut [T]) -> Shared<T> {
    Shared(v.as_mut_ptr(), v.len())
}

impl Million {
    pub fn new(turn: usize, grouped: bool) -> Self {
        let now = Columns {
            places: (0..THINGS).map(|n| Place { p: [f64::from(n as u32 % 1000) * 20.0, 0.0, f64::from(n as u32 / 1000) * 20.0], q: [0.0, 0.0, 0.0, 1.0] }).collect(),
            speeds: (0..THINGS).map(|n| [draw(1, 0, n as u64) - 0.5, 0.0, draw(2, 0, n as u64) - 0.5, 0.0, 0.0, 0.0]).collect(),
            needs: (0..THINGS).map(|n| std::array::from_fn(|k| draw(3, k as u64, n as u64))).collect(),
            facts: (0..THINGS as u32).map(|n| std::array::from_fn(|k| n ^ k as u32)).collect(),
        };
        let blocks = THINGS.div_ceil(BLOCK);
        Self { now, step: 0, marks: std::array::from_fn(|_| vec![0; blocks]), turn, grouped }
    }

    /// The thing of a rank among those that move.
    fn moves(&self, n: usize) -> bool {
        if self.grouped { n < MOVERS } else { n.is_multiple_of(THINGS / MOVERS) }
    }

    pub fn step(&mut self, threads: usize) {
        self.step += 1;
        let step = self.step;
        let (turn, grouped) = (self.turn, self.grouped);
        let count = THINGS.div_ceil(TASK);
        let marks: Vec<Shared<u64>> = self.marks.iter_mut().map(|m| shared(m)).collect();
        // What moves.
        {
            let (places, speeds) = (shared(&mut self.now.places), shared(&mut self.now.speeds));
            let last = if grouped { MOVERS.div_ceil(TASK) } else { count };
            tasks(threads, last, |task| {
                let (from, to) = (task * TASK, ((task + 1) * TASK).min(if grouped { MOVERS } else { THINGS }));
                // SAFETY: each task's own range; a task holds whole blocks.
                let (p, v, mp, mv) = unsafe { (places.slice(from, to), speeds.slice(from, to), marks[0].slice(from / BLOCK, to.div_ceil(BLOCK)), marks[1].slice(from / BLOCK, to.div_ceil(BLOCK))) };
                for n in (0..to - from).step_by(if grouped { 1 } else { THINGS / MOVERS }) {
                    let (p, v) = (&mut p[n], &mut v[n]);
                    for (axis, k) in [(0, 0), (2, 2)] {
                        let next = p.p[axis] + f64::from(v[k]) * 0.1;
                        if (0.0..20_000.0).contains(&next) {
                            p.p[axis] = next;
                        } else {
                            v[k] = -v[k];
                            mv[n / BLOCK] = step;
                        }
                    }
                    mp[n / BLOCK] = step;
                }
            });
        }
        // Minds: one thing in `turn` at each step reads its neighbours' needs as they were, writes
        // its own, and defers what it gives another.
        let before = &self.now.needs;
        let per = THINGS / turn;
        let first = (step as usize % turn) * per;
        let minds = per.div_ceil(TASK / 16);
        let deferred = tasks(threads, minds, |task| {
            let mut own = Vec::new();
            let mut gifts = Vec::new();
            for n in first + task * (TASK / 16)..(first + (task + 1) * (TASK / 16)).min(first + per) {
                let mut need = before[n];
                for k in 0..8 {
                    // Eight others, anywhere in the city.
                    let other = (mix((n as u64) << 8 | k) % THINGS as u64) as usize;
                    let theirs = before[other];
                    need[k as usize % 4] = 0.98 * need[k as usize % 4] + 0.02 * theirs[(k as usize + 1) % 4];
                }
                need[0] = (need[0] + 0.3 * draw(9, step, n as u64)).min(4.0);
                if need[0] > 1.0 {
                    need[0] -= 1.0;
                    gifts.push(((mix(n as u64 ^ step) % THINGS as u64) as usize, 1u32));
                }
                own.push((n, need));
            }
            (own, gifts)
        });
        for (own, gifts) in deferred {
            for (n, need) in own {
                self.now.needs[n] = need;
                self.marks[2][n / BLOCK] = step;
            }
            for (n, gift) in gifts {
                let facts = &mut self.now.facts[n];
                facts[(step % 12) as usize] = facts[(step % 12) as usize].wrapping_mul(31).wrapping_add(gift);
                self.marks[3][n / BLOCK] = step;
            }
        }
    }

    pub fn hash(&self) -> u64 {
        let mut h = Hash::new();
        for p in &self.now.places {
            p.p.iter().for_each(|x| h.word(x.to_bits()));
        }
        self.now.speeds.iter().flatten().for_each(|x| h.word(u64::from(x.to_bits())));
        self.now.needs.iter().flatten().for_each(|x| h.word(u64::from(x.to_bits())));
        self.now.facts.iter().flatten().for_each(|&x| h.word(u64::from(x)));
        h.0
    }

    fn copy_whole(&self, to: &mut Columns, threads: usize) {
        fn part<T: Copy + Send + Sync>(from: &[T], to: &mut [T], threads: usize) {
            if threads == 1 {
                to.copy_from_slice(from);
                return;
            }
            let shared = shared(to);
            tasks(threads, from.len().div_ceil(TASK), |n| {
                let (a, b) = (n * TASK, ((n + 1) * TASK).min(from.len()));
                // SAFETY: each task's own range.
                unsafe { shared.slice(a, b) }.copy_from_slice(&from[a..b]);
            });
        }
        part(&self.now.places, &mut to.places, threads);
        part(&self.now.speeds, &mut to.speeds, threads);
        part(&self.now.needs, &mut to.needs, threads);
        part(&self.now.facts, &mut to.facts, threads);
    }

    /// Brings a copy of step `since` to now: the blocks changed after it alone. Gives the bytes.
    fn copy_changed(&self, to: &mut Columns, since: u64) -> usize {
        fn part<T: Copy>(from: &[T], to: &mut [T], marks: &[u64], since: u64) -> usize {
            let mut bytes = 0;
            for (block, &mark) in marks.iter().enumerate() {
                if mark > since {
                    let (a, b) = (block * BLOCK, ((block + 1) * BLOCK).min(from.len()));
                    to[a..b].copy_from_slice(&from[a..b]);
                    bytes += (b - a) * size_of::<T>();
                }
            }
            bytes
        }
        part(&self.now.places, &mut to.places, &self.marks[0], since)
            + part(&self.now.speeds, &mut to.speeds, &self.marks[1], since)
            + part(&self.now.needs, &mut to.needs, &self.marks[2], since)
            + part(&self.now.facts, &mut to.facts, &self.marks[3], since)
    }
}

pub fn run(args: &[String]) {
    let threads: usize = args.first().and_then(|a| a.parse().ok()).unwrap_or(1);
    if args.get(1).is_some_and(|a| a == "check") {
        for grouped in [true, false] {
            let run = |threads| {
                let mut w = Million::new(300, grouped);
                (0..120).map(|n| { w.step(threads); if n % 20 == 19 { w.hash() } else { 0 } }).collect::<Vec<_>>()
            };
            let one = run(1);
            let same: Vec<_> = [0, 2, 4, 8, 16].map(|t| (t, run(t) == one)).to_vec();
            println!("Q18  million    {} movers side by side {grouped}: 120 steps, the same hash on each count of threads: {same:?}", if same.iter().all(|s| s.1) { "yes" } else { "NO " });
            // A copy kept by its changes alone is the world.
            let mut w = Million::new(300, grouped);
            let mut kept = w.now.clone();
            let mut exact = true;
            for n in 0..30 {
                w.step(4);
                w.copy_changed(&mut kept, w.step - 1);
                if n % 10 == 9 {
                    let copied = Million { now: kept.clone(), step: w.step, marks: Default::default(), turn: 300, grouped };
                    exact &= copied.hash() == w.hash();
                }
            }
            println!("Q14  million    {} movers side by side {grouped}: a copy brought up to date by what changed is the world", if exact { "yes" } else { "NO " });
            // Put back, the number of its step with it, it runs on as it did.
            let (kept, at) = (w.now.clone(), w.step);
            let run = |w: &mut Million| (0..8).map(|_| { w.step(4); w.hash() }).collect::<Vec<_>>();
            let first = run(&mut w);
            (w.now, w.step) = (kept, at);
            println!("Q17  million    {} movers side by side {grouped}: put back, its eight steps run again are the same", if run(&mut w) == first { "yes" } else { "NO " });
            assert!(w.moves(0));
        }
        return;
    }
    for (turn, grouped, name) in [(300, true, "looked at every 5 s"), (60, true, "looked at every second"), (300, false, "every 5 s, the movers scattered")] {
        let mut w = Million::new(turn, grouped);
        let mut kept = w.now.clone();
        for _ in 0..30 {
            w.step(threads);
        }
        w.copy_whole(&mut kept, 1);
        let (mut step, mut whole, mut changed, mut second, mut back) = (Samples::new(), Samples::new(), Samples::new(), Samples::new(), Samples::new());
        let time = |s: &mut Samples, work: &mut dyn FnMut()| {
            let from = Instant::now();
            work();
            s.add(from.elapsed().as_nanos() as u64);
        };
        let mut bytes = 0;
        for _ in 0..600 {
            time(&mut step, &mut || w.step(threads));
            time(&mut changed, &mut || bytes = w.copy_changed(&mut kept, w.step - 1));
        }
        let (mut three, mut bytes_three) = (Samples::new(), 0);
        for _ in 0..200 {
            let since = w.step;
            (0..3).for_each(|_| w.step(threads));
            time(&mut three, &mut || bytes_three = w.copy_changed(&mut kept, since));
        }
        let mut bytes_second = 0;
        for _ in 0..40 {
            let since = w.step;
            (0..60).for_each(|_| w.step(threads));
            time(&mut second, &mut || bytes_second = w.copy_changed(&mut kept, since));
        }
        for _ in 0..200 {
            w.step(threads);
            time(&mut whole, &mut || w.copy_whole(&mut kept, threads));
            w.step(threads);
            time(&mut back, &mut || {
                std::mem::swap(&mut w.now, &mut kept);
                kept.places.copy_from_slice(&w.now.places);
                kept.speeds.copy_from_slice(&w.now.speeds);
                kept.needs.copy_from_slice(&w.now.needs);
                kept.facts.copy_from_slice(&w.now.facts);
            });
        }
        tell("L2", "million", threads, &format!("{name}: a step"), step, 1140.0);
        tell("L10", "million", threads, &format!("{name}: a copy kept up to date at each step, {bytes} bytes"), changed, 1000.0);
        tell("L10", "million", threads, &format!("{name}: a copy of what three steps changed, {bytes_three} bytes"), three, 1000.0);
        tell("L10", "million", threads, &format!("{name}: a copy of what a second changed, {bytes_second} bytes"), second, 1000.0);
        tell("L10", "million", threads, &format!("{name}: a whole copy"), whole, 0.0);
        tell("-", "million", threads, &format!("{name}: put back whole"), back, 0.0);
    }
}
