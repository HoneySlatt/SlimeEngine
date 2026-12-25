//! Two runs in one process never meet: each gives, beside another run, what it gives alone, whether
//! their frames take turns on one thread or run on two
//! (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`).

use std::sync::Barrier;
use std::time::Duration;

use slime_reflect::Value;
use slime_sim::{Action, AppError, Host, HostConfig, Simulation, SimulationContext, StepContext};
use slime_world::{Command, Transform, World};

const FRAMES: u32 = 240;

/// Walking, looking around, and giving up.
const WALK: Action = Action::new("walk");
const LOOK: Action = Action::new("look");
const GIVE_UP: Action = Action::new("give up");

/// Walks its hero while told to, and writes down all that its host tells it.
#[derive(Default)]
struct Walker {
    seen: Vec<String>,
}

fn hero_x(world: &World) -> f64 {
    let hero = world.find(&"hero".parse().expect("an identity"));
    let at = hero.and_then(|hero| world.get::<Transform>(hero));
    at.expect("the hero stands").translation.x
}

impl Simulation for Walker {
    fn start(
        &mut self,
        _ctx: &mut SimulationContext<'_>,
        world: &mut World,
    ) -> Result<(), AppError> {
        let hero = world.spawn_keyed("hero")?;
        world.insert(hero, Transform::IDENTITY);
        Ok(())
    }

    fn fixed_step(&mut self, ctx: &mut StepContext<'_>, world: &mut World) {
        self.seen
            .push(format!("step {} {:?}", ctx.steps(), ctx.input()));
        if ctx.input().held(WALK) {
            let hero = world.find(&"hero".parse().expect("an identity"));
            let mut at = world
                .get_mut::<Transform>(hero.expect("the hero stands"))
                .expect("placed");
            at.translation.x += ctx.step().as_secs_f64();
        }
    }

    fn update(&mut self, ctx: &mut SimulationContext<'_>, world: &World) {
        self.seen.push(format!(
            "{:?} {:?} {} {}",
            ctx.time(),
            ctx.input(),
            hero_x(world),
            ctx.exit_requested(),
        ));
        if ctx.input().pressed(GIVE_UP) {
            ctx.exit_with_error("the hero gave up");
        }
    }

    fn stop(&mut self, _ctx: &mut SimulationContext<'_>, world: &mut World) {
        self.seen.push(format!("stop {}", hero_x(world)));
    }
}

/// The command that sets the x of `entity`.
fn place(entity: &str, x: f64) -> Command {
    Command::SetProperty {
        entity: entity.parse().expect("an identity"),
        component: "Transform".to_owned(),
        path: "translation.x".parse().expect("a path"),
        value: Value::F64(x),
    }
}

/// A run and what drives it. The two kinds differ in all that a host holds: the length of a step,
/// the speed, the input, the commands, the pauses, and how the run ends.
struct Run {
    first: bool,
    host: Host,
    game: Walker,
}

impl Run {
    fn new(first: bool) -> Self {
        let config = HostConfig {
            fixed_step: Duration::from_millis(if first { 10 } else { 7 }),
            ..HostConfig::default()
        };
        let (mut host, mut game) = (Host::new(&config), Walker::default());
        host.start(&mut game).expect("the walk starts");
        Self { first, host, game }
    }

    /// The frame `frame`, with what its driver does before it.
    fn frame(&mut self, frame: u32) {
        let first = self.first;
        let (input, every) = (self.host.input_mut(), if first { 40 } else { 25 });
        match frame % every {
            3 => input.set_after(WALK, 1.0, Duration::from_millis(2)),
            20 => input.set(WALK, 0.0),
            _ => {}
        }
        if first && frame % 50 == 10 {
            input.turn(LOOK, frame as f32 / 100.0);
        }
        if !first && frame == FRAMES - 10 {
            input.set(GIVE_UP, 1.0);
        }
        let control = self.host.control_mut();
        match (first, frame) {
            (true, 60) => control.set_speed(0.5),
            (true, 90) => control.pause(),
            (true, 95) => control.ask_steps(3),
            (true, 110) => control.resume(),
            (true, 200) => control.waker().wake(),
            (true, 230) => control.stopper().stop(),
            (false, 30) => control.set_speed(3.0),
            (false, 150) => control.hold(true),
            (false, 170) => control.hold(false),
            _ => {}
        }
        if frame.is_multiple_of(if first { 33 } else { 21 }) {
            let whom = if first || frame.is_multiple_of(2) {
                "hero"
            } else {
                "nobody"
            };
            control.send(place(whom, f64::from(frame))).expect("room");
        }
        let real = Duration::from_millis(if first { 16 } else { 5 });
        self.host.frame(&mut self.game, real);
        let refused = self.host.control().refused().len();
        let woken = self.host.take_wake();
        self.game.seen.push(format!(
            "after: {refused} refused, woken {woken}, {:?}",
            self.host.ending()
        ));
    }

    /// Ends the run, and gives all that it wrote down.
    fn end(mut self) -> Vec<String> {
        self.host.stop(&mut self.game);
        let error = self.host.take_error().map(|error| error.to_string());
        self.game.seen.push(format!("{error:?}"));
        self.game.seen
    }
}

/// What a run gives when no other is there.
fn alone(first: bool) -> Vec<String> {
    let mut run = Run::new(first);
    for frame in 0..FRAMES {
        run.frame(frame);
    }
    run.end()
}

/// The frames of two runs, taking turns.
fn in_turns() -> [Vec<String>; 2] {
    let (mut one, mut two) = (Run::new(true), Run::new(false));
    for frame in 0..FRAMES {
        one.frame(frame);
        two.frame(frame);
    }
    [one.end(), two.end()]
}

/// The frames of two runs on two threads, each frame begun together, so that the two overlap.
fn on_two_threads() -> [Vec<String>; 2] {
    let together = Barrier::new(2);
    let run = |first| {
        let mut run = Run::new(first);
        for frame in 0..FRAMES {
            together.wait();
            run.frame(frame);
        }
        run.end()
    };
    std::thread::scope(|threads| {
        let one = threads.spawn(|| run(true));
        let two = threads.spawn(|| run(false));
        [one.join().expect("it ran"), two.join().expect("it ran")]
    })
}

/// One test, so that no other run of the process comes before the two alone: a state that the
/// process kept would then show in them too, and hide. The second runs first, as the first alone
/// is stopped from outside, which would last.
#[test]
fn two_runs_side_by_side_never_meet() {
    let two = alone(false);
    let one = alone(true);
    // What is compared differs between the two, and says how each ended.
    let says = |run: &[String], what: &str| run.iter().any(|line| line.contains(what));
    assert!(says(&one, "woken true") && says(&one, "Stopped") && !says(&one, "gave up"));
    assert!(says(&two, "gave up") && says(&two, "1 refused") && !says(&two, "woken true"));

    assert_eq!(in_turns(), [one.clone(), two.clone()]);
    assert_eq!(on_two_threads(), [one, two]);
}
