//! Tests of the lifecycle of a game's simulation, driven by `slime_app::run` in headless mode; the
//! phases of a frame, game time and commands are `slime-sim`'s to test. The windowed lifecycle,
//! with a presentation, is checked by `windowed_lifecycle.rs`, which `scripts/check.sh` runs in a
//! headless compositor (ADR-0024), and the errors of a windowed run by `windowed_errors.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use slime_app::{AppConfig, AppError, HostConfig, RunError, Simulation, SimulationContext, run};
use slime_world::World;

const STEP: Duration = Duration::from_millis(10);

#[derive(Debug, PartialEq, Eq)]
enum Call {
    Start,
    FixedStep(Duration),
    Update {
        index: u64,
        delta: Duration,
        elapsed: Duration,
    },
    Stop,
}

/// Records every call it receives, and requests an exit or fails where it is told to.
#[derive(Default)]
struct Recorder {
    calls: Vec<Call>,
    exit_in_start: bool,
    fail_in_start: bool,
    exit_in_update_of_frame: Option<u64>,
    fail_in_update_of_frame: Option<u64>,
    fail_in_stop: bool,
    panic_in_start: bool,
    panic_in_update_of_frame: Option<u64>,
    /// The fraction of a fixed step left to run, as each `update` reads it.
    alphas: Vec<f64>,
}

impl Simulation for Recorder {
    fn start(
        &mut self,
        ctx: &mut SimulationContext<'_>,
        _world: &mut World,
    ) -> Result<(), AppError> {
        self.calls.push(Call::Start);
        if self.fail_in_start {
            return Err("no save file".into());
        }
        if self.panic_in_start {
            panic!("the zone is not whole");
        }
        if self.exit_in_start {
            ctx.request_exit();
        }
        Ok(())
    }

    fn fixed_step(&mut self, ctx: &mut SimulationContext<'_>, _world: &mut World) {
        self.calls.push(Call::FixedStep(ctx.time().game().step()));
    }

    fn update(&mut self, ctx: &mut SimulationContext<'_>, _world: &mut World) {
        let frame = *ctx.time().real();
        self.calls.push(Call::Update {
            index: frame.index(),
            delta: frame.delta(),
            elapsed: frame.elapsed(),
        });
        self.alphas.push(ctx.time().game().alpha());
        if self.exit_in_update_of_frame == Some(frame.index()) {
            ctx.request_exit();
        }
        if self.fail_in_update_of_frame == Some(frame.index()) {
            ctx.exit_with_error("the save file is corrupt");
            // Only the first error is returned.
            ctx.exit_with_error("the second error");
        }
        if self.panic_in_update_of_frame == Some(frame.index()) {
            panic!("the hero fell through the floor at frame {}", frame.index());
        }
    }

    fn stop(&mut self, ctx: &mut SimulationContext<'_>, _world: &mut World) {
        self.calls.push(Call::Stop);
        if self.fail_in_stop {
            ctx.exit_with_error("cannot write the save file");
        }
    }
}

/// Sends the engine's log to the test harness, which shows it only for a failing test, instead of
/// the real standard error, which a `SLIME_LOG=trace` left in the shell would flood. `run` keeps
/// the subscriber that exists.
fn quiet_logs() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
}

fn config(frame_limit: Option<u64>) -> AppConfig {
    quiet_logs();
    AppConfig {
        frame_limit,
        host: HostConfig {
            fixed_step: STEP,
            ..HostConfig::default()
        },
        ..AppConfig::default()
    }
}

fn update(index: u64) -> Call {
    Call::Update {
        index,
        delta: STEP,
        elapsed: STEP * (index as u32 + 1),
    }
}

#[test]
fn runs_start_then_one_fixed_step_and_one_update_per_frame_then_stop() {
    let mut game = Recorder::default();
    run(&mut game, &mut (), &config(Some(3))).expect("this game starts");
    assert_eq!(
        game.calls,
        [
            Call::Start,
            Call::FixedStep(STEP),
            update(0),
            Call::FixedStep(STEP),
            update(1),
            Call::FixedStep(STEP),
            update(2),
            Call::Stop,
        ]
    );
}

#[test]
fn an_exit_request_lets_the_current_frame_finish_and_runs_no_other() {
    let mut game = Recorder {
        exit_in_update_of_frame: Some(1),
        ..Recorder::default()
    };
    run(&mut game, &mut (), &config(None)).expect("this game starts");
    assert_eq!(
        game.calls,
        [
            Call::Start,
            Call::FixedStep(STEP),
            update(0),
            Call::FixedStep(STEP),
            update(1),
            Call::Stop,
        ]
    );
}

#[test]
fn an_exit_requested_during_start_runs_no_frame() {
    let mut game = Recorder {
        exit_in_start: true,
        ..Recorder::default()
    };
    run(&mut game, &mut (), &config(None)).expect("this game starts");
    assert_eq!(game.calls, [Call::Start, Call::Stop]);
}

#[test]
fn a_start_error_stops_the_run_without_frames_or_stop() {
    let mut game = Recorder {
        fail_in_start: true,
        ..Recorder::default()
    };
    let error = run(&mut game, &mut (), &config(None)).expect_err("the start error is returned");
    assert!(
        matches!(error, RunError::Init(_)),
        "unexpected error: {error:?}"
    );
    assert_eq!(
        std::error::Error::source(&error).map(ToString::to_string),
        Some("no save file".to_owned())
    );
    assert_eq!(game.calls, [Call::Start]);
}

#[test]
fn a_frame_limit_of_zero_runs_no_frame() {
    let mut game = Recorder::default();
    run(&mut game, &mut (), &config(Some(0))).expect("this game starts");
    assert_eq!(game.calls, [Call::Start, Call::Stop]);
}

#[test]
fn headless_time_is_simulated_and_identical_between_runs() {
    let mut first = Recorder::default();
    let mut second = Recorder::default();
    run(&mut first, &mut (), &config(Some(600))).expect("this game starts");
    run(&mut second, &mut (), &config(Some(600))).expect("this game starts");

    assert_eq!(first.calls, second.calls);
    assert_eq!(first.calls.len(), 1 + 600 * 2 + 1);
    assert_eq!(first.calls[first.calls.len() - 2], update(599));
}

#[test]
fn update_reads_the_fraction_of_a_fixed_step_left_to_run() {
    let mut game = Recorder::default();
    // Frames limited to 4 ms of a 10 ms step run a step every two or three frames.
    let mut limited = config(Some(5));
    limited.host.max_frame_delta = Duration::from_millis(4);
    run(&mut game, &mut (), &limited).expect("this game starts");
    assert_eq!(game.alphas, [0.4, 0.8, 0.2, 0.6, 0.0]);

    let mut game = Recorder::default();
    run(&mut game, &mut (), &config(Some(3))).expect("this game starts");
    assert_eq!(game.alphas, [0.0, 0.0, 0.0]);
}

/// The run's error, and the message of its source.
fn app_error(result: Result<(), RunError>) -> String {
    let error = result.expect_err("the game's error is returned");
    assert!(
        matches!(error, RunError::App(_)),
        "unexpected error: {error:?}"
    );
    std::error::Error::source(&error)
        .expect("the game's error is the source")
        .to_string()
}

#[test]
fn an_error_in_a_frame_lets_it_finish_runs_stop_and_is_returned() {
    let mut game = Recorder {
        fail_in_update_of_frame: Some(1),
        ..Recorder::default()
    };
    let result = run(&mut game, &mut (), &config(None));
    assert_eq!(app_error(result), "the save file is corrupt");
    assert_eq!(
        game.calls,
        [
            Call::Start,
            Call::FixedStep(STEP),
            update(0),
            Call::FixedStep(STEP),
            update(1),
            Call::Stop,
        ]
    );
}

#[test]
fn an_error_in_stop_fails_a_run_that_ended_well() {
    let mut game = Recorder {
        fail_in_stop: true,
        ..Recorder::default()
    };
    let result = run(&mut game, &mut (), &config(Some(1)));
    assert_eq!(app_error(result), "cannot write the save file");
}

#[test]
fn a_panic_in_a_frame_ends_the_run_with_its_error_without_stop() {
    // An exit asked before the panic, in the same frame, runs no `stop` either.
    let mut game = Recorder {
        exit_in_update_of_frame: Some(1),
        fail_in_update_of_frame: Some(1),
        panic_in_update_of_frame: Some(1),
        ..Recorder::default()
    };
    let result = run(&mut game, &mut (), &config(None));
    match result {
        Err(RunError::Panicked(message)) => {
            assert_eq!(message, "the hero fell through the floor at frame 1");
        }
        other => panic!("not the panic's error: {other:?}"),
    }
    assert_eq!(
        game.calls,
        [
            Call::Start,
            Call::FixedStep(STEP),
            update(0),
            Call::FixedStep(STEP),
            update(1),
        ],
        "no stop, nor any call after the panic"
    );
}

#[test]
fn a_panic_in_start_ends_the_run_with_its_error_without_frames_or_stop() {
    let mut game = Recorder {
        panic_in_start: true,
        ..Recorder::default()
    };
    let error = run(&mut game, &mut (), &config(None)).expect_err("the panic's error");
    assert_eq!(
        error.to_string(),
        "the application panicked: the zone is not whole"
    );
    assert_eq!(game.calls, [Call::Start]);
}

#[test]
fn a_headless_run_on_demand_runs_a_frame_only_when_something_asks_for_one() {
    /// Woken four times, 40 ms apart, from a thread of its own, then once more, 200 ms later, to
    /// stop.
    #[derive(Default)]
    struct Woken {
        frames: u32,
        steps: u32,
        done: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }
    impl Simulation for Woken {
        fn start(
            &mut self,
            ctx: &mut SimulationContext<'_>,
            _: &mut World,
        ) -> Result<(), AppError> {
            let (waker, done) = (ctx.waker(), Arc::clone(&self.done));
            self.thread = Some(std::thread::spawn(move || {
                for _ in 0..4 {
                    std::thread::sleep(Duration::from_millis(40));
                    waker.wake();
                }
                std::thread::sleep(Duration::from_millis(200));
                done.store(true, Ordering::SeqCst);
                waker.wake();
            }));
            Ok(())
        }
        fn fixed_step(&mut self, _: &mut SimulationContext<'_>, _: &mut World) {
            self.steps += 1;
        }
        fn update(&mut self, ctx: &mut SimulationContext<'_>, _: &mut World) {
            self.frames += 1;
            if self.done.load(Ordering::SeqCst) {
                ctx.request_exit();
            }
        }
    }
    let mut woken = Woken::default();
    let config = AppConfig {
        max_frame_rate: 100,
        on_demand: true,
        ..AppConfig::default()
    };
    let started = std::time::Instant::now();
    run(&mut woken, &mut (), &config).expect("this program starts");
    woken.thread.take().expect("started").join().expect("woken");
    assert!(
        started.elapsed() >= Duration::from_millis(360),
        "{:?}",
        started.elapsed()
    );
    // The first frame, then one for each of the five wakes, 40 ms apart or more, of which two
    // might merge on a loaded machine: a run that missed its wakes would run fewer, and one paced
    // at 100 frames per second would have run 36.
    assert!((4..=6).contains(&woken.frames), "{} frames", woken.frames);
    assert_eq!(woken.steps, woken.frames, "one fixed step per frame");
}

#[test]
fn a_run_stopped_from_another_thread_stops_as_after_an_exit_request_and_alone() {
    /// Counts its frames, and gives what stops it to a thread of its own.
    #[derive(Default)]
    struct Stopped {
        frames: u32,
        ended: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }
    impl Simulation for Stopped {
        fn update(&mut self, _: &mut SimulationContext<'_>, _: &mut World) {
            self.frames += 1;
        }
        fn stop(&mut self, ctx: &mut SimulationContext<'_>, _: &mut World) {
            assert!(ctx.exit_requested());
            self.ended.store(true, Ordering::SeqCst);
        }
        fn start(
            &mut self,
            ctx: &mut SimulationContext<'_>,
            _: &mut World,
        ) -> Result<(), AppError> {
            let (stopper, waker) = (ctx.stopper(), ctx.waker());
            let ended = Arc::clone(&self.ended);
            self.thread = Some(std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                stopper.stop();
                // Wakes a run that missed the stop, which its limit then ends.
                while !ended.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                    waker.wake();
                }
            }));
            Ok(())
        }
    }
    let mut stopped = Stopped::default();
    let config = AppConfig {
        frame_limit: Some(20),
        on_demand: true,
        ..self::config(None)
    };
    run(&mut stopped, &mut (), &config).expect("it stops well");
    stopped
        .thread
        .take()
        .expect("started")
        .join()
        .expect("it stopped the run");
    assert_eq!(
        stopped.frames, 1,
        "the first frame alone, none after the stop"
    );
    // Another run goes on to its end.
    let mut game = Recorder::default();
    run(&mut game, &mut (), &self::config(Some(3))).expect("this game starts");
    assert_eq!(game.calls.len(), 1 + 3 * 2 + 1);
}
