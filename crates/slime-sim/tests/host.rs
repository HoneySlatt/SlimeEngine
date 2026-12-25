//! Tests of the phases of a frame, game time, the input and the commands, on hosts that the tests
//! drive themselves.

use std::time::Duration;

use slime_reflect::Value;
use slime_sim::{
    AppError, Ending, Host, HostConfig, KeyCode, MAX_COMMANDS, Simulation, SimulationContext,
};
use slime_world::{Command, Entity, Transform, World};

const STEP: Duration = Duration::from_millis(10);

fn config() -> HostConfig {
    HostConfig {
        fixed_step: STEP,
        ..HostConfig::default()
    }
}

/// Moves a hero 1 m along x at each fixed step and a marker in each `update`; records, in each
/// `update`, where the world draws the hero at the frame's fraction of a step, and the phases as
/// they ran.
#[derive(Default)]
struct Mover {
    hero: Option<Entity>,
    marker: Option<Entity>,
    /// Where the world draws the hero in each `update`.
    drawn: Vec<f64>,
    /// The phases as they ran: `step <x>` for a fixed step, `update <x>` for an update, with the
    /// hero's x as each found it.
    phases: Vec<String>,
}

impl Mover {
    fn x(world: &World, entity: Option<Entity>, alpha: f64) -> f64 {
        world
            .interpolated_transform(entity.expect("spawned"), alpha)
            .expect("placed")
            .translation
            .x
    }
}

impl Simulation for Mover {
    fn start(
        &mut self,
        _ctx: &mut SimulationContext<'_>,
        world: &mut World,
    ) -> Result<(), AppError> {
        for (key, entity) in [("hero", &mut self.hero), ("marker", &mut self.marker)] {
            let spawned = world.spawn_keyed(key)?;
            world.insert(spawned, Transform::IDENTITY);
            *entity = Some(spawned);
        }
        Ok(())
    }

    fn fixed_step(&mut self, _ctx: &mut SimulationContext<'_>, world: &mut World) {
        let hero = self.hero.expect("spawned");
        let mut transform = world.get_mut::<Transform>(hero).expect("placed");
        self.phases
            .push(format!("step {}", transform.translation.x));
        transform.translation.x += 1.0;
    }

    fn update(&mut self, ctx: &mut SimulationContext<'_>, world: &mut World) {
        let alpha = ctx.time().game().alpha();
        self.drawn.push(Self::x(world, self.hero, alpha));
        let hero = world.get::<Transform>(self.hero.expect("spawned"));
        let x = hero.expect("placed").translation.x;
        self.phases.push(format!("update {x}"));
        // Moved outside a fixed step: drawn at once where it goes.
        let marker = self.marker.expect("spawned");
        let x = ctx.time().real().index() as f64 * 10.0;
        world
            .get_mut::<Transform>(marker)
            .expect("placed")
            .translation
            .x = x;
        assert_eq!(Self::x(world, self.marker, alpha), x);
    }
}

#[test]
fn the_world_draws_what_moved_during_a_fixed_step_between_its_two_transforms() {
    let mut game = Mover::default();
    // Frames limited to 4 ms of a 10 ms step: the fractions 0.4, 0.8, 0.2, 0.6 and 0.0, a step in
    // the third frame and in the fifth.
    let mut host = Host::new(&HostConfig {
        max_frame_delta: Duration::from_millis(4),
        ..config()
    });
    host.start(&mut game).expect("this game starts");
    for _ in 0..5 {
        host.frame(&mut game, STEP);
    }
    // Not moved, not moved, 0.2 of the first step, 0.6 of it, then the second step's start.
    let expected = [0.0, 0.0, 0.2, 0.6, 1.0];
    for (drawn, expected) in game.drawn.iter().zip(expected) {
        assert!((drawn - expected).abs() < 1e-9, "{:?}", game.drawn);
    }
    assert_eq!(game.drawn.len(), 5);
}

/// A host of `game`, started, its fixed steps of `STEP`.
fn host(game: &mut impl Simulation) -> Host {
    let mut host = Host::new(&config());
    host.start(game).expect("this game starts");
    host
}

/// The command that sets the hero's x.
fn place_hero(x: f64) -> Command {
    Command::SetProperty {
        entity: "hero".parse().expect("an identity"),
        component: "Transform".to_owned(),
        path: "translation.x".parse().expect("a path"),
        value: Value::F64(x),
    }
}

#[test]
fn a_frame_applies_the_commands_then_runs_its_fixed_steps_then_its_update() {
    let mut game = Mover::default();
    let mut host = host(&mut game);
    host.frame(&mut game, STEP * 2);
    // Sent during the frame: applied at the next one's start, before its steps.
    host.control_mut().send(place_hero(10.0)).expect("room");
    assert_eq!(game.phases, ["step 0", "step 1", "update 2"]);
    host.frame(&mut game, STEP);
    assert!(host.control().refused().is_empty());
    assert_eq!(game.phases[3..], ["step 10", "update 11"]);
    // The transforms in the world follow what the step and the update moved.
    let hero = game.hero.expect("spawned");
    assert_eq!(
        host.world()
            .global_transform(hero)
            .map(|at| at.translation.x),
        Some(11.0)
    );
}

#[test]
fn a_refused_command_changes_nothing_and_is_handed_back_for_one_frame() {
    let mut game = Mover::default();
    let mut host = host(&mut game);
    host.control_mut().pause();
    let Command::SetProperty {
        component,
        path,
        value,
        ..
    } = place_hero(3.0)
    else {
        unreachable!("`place_hero` sets a property");
    };
    let nobody = Command::SetProperty {
        entity: "nobody".parse().expect("an identity"),
        component,
        path,
        value,
    };
    host.control_mut().send(nobody.clone()).expect("room");
    host.control_mut().send(place_hero(4.0)).expect("room");
    host.frame(&mut game, STEP);
    let refused: Vec<&Command> = host.control().refused().iter().map(|(c, _)| c).collect();
    assert_eq!(refused, [&nobody]);
    assert_eq!(
        game.phases,
        ["update 4"],
        "the next command is applied all the same"
    );
    host.frame(&mut game, STEP);
    assert!(host.control().refused().is_empty());
}

/// A simulation that keeps the commands sent to it rather than applying them to the world, as an
/// editor makes steps of them, and refuses those that name no one.
#[derive(Default)]
struct Keeper {
    kept: Vec<Command>,
}

impl Simulation for Keeper {
    fn apply(&mut self, _: &mut World, command: &Command) -> Result<(), AppError> {
        if command.entity().to_string() == "nobody" {
            return Err("nobody is here".into());
        }
        self.kept.push(command.clone());
        Ok(())
    }
}

#[test]
fn a_simulation_applies_the_commands_sent_to_it_its_own_way() {
    let mut keeper = Keeper::default();
    let mut host = host(&mut keeper);
    let Command::SetProperty {
        component,
        path,
        value,
        ..
    } = place_hero(3.0)
    else {
        unreachable!("`place_hero` sets a property");
    };
    host.control_mut().send(place_hero(3.0)).expect("room");
    host.control_mut()
        .send(Command::SetProperty {
            entity: "nobody".parse().expect("an identity"),
            component,
            path,
            value,
        })
        .expect("room");
    host.frame(&mut keeper, STEP);
    assert_eq!(keeper.kept, [place_hero(3.0)]);
    let refused: Vec<String> = host
        .control()
        .refused()
        .iter()
        .map(|(command, why)| format!("{}: {why}", command.entity()))
        .collect();
    assert_eq!(refused, ["nobody: nobody is here"]);
}

#[test]
fn at_a_quarter_of_the_speed_a_step_runs_at_every_fourth_frame_and_what_moves_is_drawn_between() {
    let mut game = Mover::default();
    let mut host = host(&mut game);
    host.control_mut().set_speed(0.25);
    for _ in 0..12 {
        host.frame(&mut game, STEP);
    }
    let phases: Vec<&str> = game
        .phases
        .iter()
        .map(|phase| phase.split(' ').next().expect("a phase"))
        .collect();
    let four = ["update", "update", "update", "step", "update"];
    assert_eq!(phases, [four, four, four].concat());
    // A quarter of a step further at each frame: the hero moves 1 m a step.
    let expected = [
        0.0, 0.0, 0.0, 0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0,
    ];
    for (drawn, expected) in game.drawn.iter().zip(expected) {
        assert!((drawn - expected).abs() < 1e-9, "{:?}", game.drawn);
    }
    assert_eq!(host.control().time().game().steps(), 3);
}

#[test]
fn paused_no_step_runs_and_one_step_runs_exactly_one() {
    let mut game = Mover::default();
    let mut host = host(&mut game);
    host.control_mut().pause();
    for _ in 0..3 {
        host.frame(&mut game, STEP);
    }
    assert_eq!(game.phases, ["update 0"; 3], "the update runs, no step");
    host.control_mut().step();
    host.frame(&mut game, STEP);
    host.frame(&mut game, STEP);
    assert_eq!(game.phases[3..], ["step 0", "update 1", "update 1"]);
    assert_eq!(host.control().time().game().steps(), 1);
    assert_eq!(host.control().time().game().delta(), Duration::ZERO);
    host.control_mut().resume();
    host.frame(&mut game, STEP);
    assert_eq!(game.phases[6..], ["step 1", "update 2"]);
}

/// Records, at each update, whether E was put down in the frame and whether it is held.
#[derive(Default)]
struct Keys {
    seen: Vec<(bool, bool)>,
}

impl Simulation for Keys {
    fn update(&mut self, ctx: &mut SimulationContext<'_>, _world: &mut World) {
        let keys = ctx.input().keys();
        self.seen
            .push((keys.pressed(KeyCode::KeyE), keys.held(KeyCode::KeyE)));
    }
}

#[test]
fn a_key_put_down_is_pressed_in_the_next_frame_alone_and_held_until_let_go() {
    let mut game = Keys::default();
    let mut host = host(&mut game);
    host.input_mut().keys_mut().press(KeyCode::KeyE);
    host.frame(&mut game, STEP);
    host.frame(&mut game, STEP);
    host.input_mut().keys_mut().release(KeyCode::KeyE);
    host.frame(&mut game, STEP);
    assert_eq!(game.seen, [(true, true), (false, true), (false, false)]);
}

#[test]
fn at_60_hz_and_a_quarter_of_the_speed_what_moves_is_drawn_a_quarter_of_a_step_further_each_frame()
{
    let mut game = Mover::default();
    let config = HostConfig::default();
    let mut host = Host::new(&config);
    host.start(&mut game).expect("this game starts");
    host.control_mut().set_speed(0.25);
    for _ in 0..8 {
        host.frame(&mut game, config.fixed_step);
    }
    // A step at the fourth frame and the eighth, but for the nanosecond that rounding adds.
    let expected = [0.0, 0.0, 0.0, 0.0, 0.25, 0.5, 0.75, 1.0];
    for (drawn, expected) in game.drawn.iter().zip(expected) {
        assert!((drawn - expected).abs() < 1e-6, "{:?}", game.drawn);
    }
}

#[test]
fn the_commands_sent_after_the_last_frame_are_applied_before_the_simulation_stops() {
    let mut game = Mover::default();
    let mut host = host(&mut game);
    host.frame(&mut game, STEP);
    host.control_mut().send(place_hero(7.0)).expect("room");
    host.stop(&mut game);
    let hero = game.hero.expect("spawned");
    let x = host
        .world()
        .get::<Transform>(hero)
        .map(|at| at.translation.x);
    assert_eq!(x, Some(7.0));
}

#[test]
fn a_full_queue_hands_the_command_back_and_the_next_frame_makes_room() {
    let mut keeper = Keeper::default();
    let mut host = host(&mut keeper);
    for sent in 0..MAX_COMMANDS {
        let sent = host.control_mut().send(place_hero(sent as f64));
        sent.expect("room");
    }
    let refused = host.control_mut().send(place_hero(-1.0));
    let full = refused.expect_err("no room");
    assert_eq!(*full.0, place_hero(-1.0));
    // Neither its text nor its debug, which an `expect` logs, holds the value.
    assert_eq!(format!("{full:?}"), "QueueFull(SetProperty hero)");
    host.frame(&mut keeper, STEP);
    // Those that had room are applied, all of them, in their order; the one handed back never was
    // in the queue, so that it is not among the simulation's refusals.
    assert_eq!(keeper.kept.len(), MAX_COMMANDS);
    assert_eq!(keeper.kept[0], place_hero(0.0));
    assert_eq!(
        keeper.kept.last(),
        Some(&place_hero((MAX_COMMANDS - 1) as f64))
    );
    assert!(host.control().refused().is_empty());
    host.control_mut().send(*full.0).expect("room again");
    host.frame(&mut keeper, STEP);
    assert_eq!(keeper.kept.last(), Some(&place_hero(-1.0)));
}

#[test]
fn real_time_counts_each_frame_and_its_duration_up_to_the_longest() {
    let mut host = host(&mut ());
    host.frame(&mut (), STEP);
    host.frame(&mut (), STEP * 3);
    let real = host.control().time().real();
    assert_eq!(
        (real.index(), real.delta(), real.elapsed()),
        (1, STEP * 3, STEP * 4)
    );
    let longest = HostConfig::default().max_frame_delta;
    host.frame(&mut (), longest * 2);
    assert_eq!(host.control().time().real().delta(), longest);
}

/// The game's first reason is kept, and the driver's after it; a stop from another thread counts
/// when neither gave one.
#[test]
fn a_run_ends_for_the_first_reason_of_the_game_or_the_driver_else_for_its_stop() {
    let ends = |act: &dyn Fn(&mut Host)| {
        let mut host = Host::new(&config());
        assert_eq!(host.ending(), None);
        assert!(!host.control().exit_requested());
        act(&mut host);
        assert!(host.control().exit_requested());
        host.ending()
    };
    let requested = |host: &mut Host| host.control_mut().request_exit();
    let stopped = |host: &mut Host| host.control().stopper().stop();
    assert_eq!(ends(&requested), Some(Ending::Requested));
    assert_eq!(ends(&stopped), Some(Ending::Stopped));
    let ending = ends(&|host| {
        requested(host);
        stopped(host);
        assert!(!host.end(), "the game's came first");
    });
    assert_eq!(ending, Some(Ending::Requested));
    let ending = ends(&|host| {
        stopped(host);
        assert!(host.end(), "a stop gives way");
        requested(host);
    });
    assert_eq!(ending, Some(Ending::Driver));
}

#[test]
fn a_failure_ends_the_run_and_its_first_error_is_the_drivers_to_take() {
    let mut host = host(&mut ());
    host.control_mut().exit_with_error("the lamp broke");
    host.control_mut().exit_with_error("the door too");
    assert_eq!(host.ending(), Some(Ending::Failed));
    let error = host.take_error().map(|error| error.to_string());
    assert_eq!(error.as_deref(), Some("the lamp broke"));
    assert!(host.take_error().is_none(), "taken once");
}

#[test]
fn a_frame_asked_for_is_forgotten_once_taken() {
    let mut host = host(&mut ());
    assert!(!host.take_frame_request() && !host.take_wake());
    host.control_mut().request_frame();
    host.control().waker().wake();
    assert!(host.take_frame_request() && host.take_wake());
    assert!(!host.take_frame_request() && !host.take_wake());
}
