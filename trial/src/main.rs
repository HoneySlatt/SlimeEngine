//! The trial of M7.0b. `trial check <library> [question ...]` answers what the load of the machine
//! does not change; `trial time <library> <threads>` takes the times; `trial million ...` the world
//! of a million things. `LIMITS.md` holds the questions.

mod car;
mod check;
mod flat;
mod jolt;
mod million;
mod person;
mod phys;
mod sim;
mod state;
mod time;

mod single {
    use rapier3d as rapier;
    pub const LABEL: &str = "rapier";
    include!("rapier_body.rs");
}
mod double {
    use rapier3d_f64 as rapier;
    pub const LABEL: &str = "rapier-f64";
    include!("rapier_body.rs");
}

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Counts what Rust holds, so as to weigh a copy whose library gives no size.
struct Counting;
static HELD: AtomicUsize = AtomicUsize::new(0);
/// It counts only while a copy is weighed, not while one is timed.
static WEIGHING: AtomicBool = AtomicBool::new(false);
fn count(more: usize, less: usize) {
    if WEIGHING.load(Ordering::Relaxed) {
        HELD.fetch_add(more, Ordering::Relaxed);
        HELD.fetch_sub(less, Ordering::Relaxed);
    }
}
// SAFETY: passes every call to the system's allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size(), 0);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        count(0, layout.size());
        unsafe { System.dealloc(at, layout) }
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size, layout.size());
        unsafe { System.realloc(at, layout, size) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The bytes that `work` leaves held.
pub fn weigh<T>(work: impl FnOnce() -> T) -> usize {
    HELD.store(0, Ordering::Relaxed);
    WEIGHING.store(true, Ordering::Relaxed);
    let kept = work();
    WEIGHING.store(false, Ordering::Relaxed);
    let bytes = HELD.load(Ordering::Relaxed);
    drop(kept);
    bytes
}

/// What the whole program holds of its heap, a C++ library's part included.
pub fn heap() -> usize {
    #[repr(C)]
    struct Info {
        fields: [usize; 10],
    }
    unsafe extern "C" {
        fn mallinfo2() -> Info;
    }
    // SAFETY: glibc's; it only reads the allocator's counts.
    let info = unsafe { mallinfo2() };
    // What is mapped apart, and what is in use in the arenas.
    info.fields[4] + info.fields[7]
}

/// One pool of threads for each count, shared by the worlds that ask for it.
pub fn pool(threads: usize) -> Arc<rayon::ThreadPool> {
    static POOLS: OnceLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> = OnceLock::new();
    let mut pools = POOLS.get_or_init(Mutex::default).lock().unwrap();
    pools
        .entry(threads.max(1))
        .or_insert_with(|| Arc::new(rayon::ThreadPoolBuilder::new().num_threads(threads.max(1)).build().unwrap()))
        .clone()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |n: usize| args.get(n).map(String::as_str).unwrap_or("");
    let library = arg(1);
    if library == "jolt" {
        println!("jolt: positions in {} precision", if jolt::double() { "double" } else { "single" });
    }
    match (arg(0), library) {
        ("check", "rapier") => check::all::<single::World>(&args[2..]),
        ("check", "rapier-f64") => check::all::<double::World>(&args[2..]),
        ("check", "jolt") => check::all::<jolt::World>(&args[2..]),
        ("check", "flat") => {
            flat::check();
            flat::check_jolt();
        }
        ("time", "rapier") => time::all::<single::World>(&args[2..]),
        ("time", "rapier-f64") => time::all::<double::World>(&args[2..]),
        ("time", "jolt") => time::all::<jolt::World>(&args[2..]),
        ("time", "flat") => {
            flat::time();
            flat::time_jolt();
        }
        ("million", _) => million::run(&args[1..]),
        _ => eprintln!("trial check|time rapier|rapier-f64|jolt|flat [...]; trial million <threads>"),
    }
}
