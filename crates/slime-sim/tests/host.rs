//! Tests of the phases of a frame, game time, the input and the commands, on hosts that the tests
//! drive themselves.

use std::time::Duration;

use slime_reflect::{Reflect, Value};
use slime_sim::{
    Action, AppError, Arrival, Ending, GameCommand, Host, HostConfig, MAX_ARRIVALS, MAX_COMMANDS,
    RunCommand, Simulation, SimulationContext, StepContext,
};
use slime_world::{Command, Entity, Transform, World};

const STEP: Duration = Duration::from_millis(10);

fn config() -> HostConfig {
    HostConfig {
        fixed_step: STEP,
        ..HostConfig::default()
    }
}

/// Moves a hero 1 m along x at each fixed step; records, in each `update`, where the world draws
/// the hero at the frame's fraction of a step, and the phases as they ran.
#[derive(Default)]
struct Mover {
    hero: Option<Entity>,
    /// Where the world draws the hero in each `update`.
    drawn: Vec<f64>,
    /// The phases as they ran: `step <x>` for a fixed step, `update <x>` for an update, with the
    /// hero's x as each found it, and the game's commands by their names.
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

/// The mover's own commands.
#[derive(Reflect)]
#[reflect(name = "mover::Order")]
enum Order {
    Restart,
}

/// A command of another game's.
#[derive(Reflect)]
#[reflect(name = "other::Order")]
enum Unknown {
    Fly,
}

impl Simulation for Mover {
    fn start(
        &mut self,
        _ctx: &mut SimulationContext<'_>,
        world: &mut World,
    ) -> Result<(), AppError> {
        let hero = world.spawn_keyed("hero")?;
        world.insert(hero, Transform::IDENTITY);
        self.hero = Some(hero);
        Ok(())
    }

    fn fixed_step(&mut self, _ctx: &mut StepContext<'_>, world: &mut World) {
        let hero = self.hero.expect("spawned");
        let mut transform = world.get_mut::<Transform>(hero).expect("placed");
        self.phases
            .push(format!("step {}", transform.translation.x));
        transform.translation.x += 1.0;
    }

    fn update(&mut self, ctx: &mut SimulationContext<'_>, world: &World) {
        let alpha = ctx.time().game().alpha();
        self.drawn.push(Self::x(world, self.hero, alpha));
        let hero = world.get::<Transform>(self.hero.expect("spawned"));
        let x = hero.expect("placed").translation.x;
        self.phases.push(format!("update {x}"));
    }

    fn command(
        &mut self,
        ctx: &mut SimulationContext<'_>,
        world: &mut World,
        command: &GameCommand,
    ) -> Result<(), AppError> {
        self.phases.push(command.name().to_owned());
        let Order::Restart = command.read()?;
        // The whole world, made anew.
        *world = World::new();
        self.start(ctx, world)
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

/// Where the hero of `game` stands, along x.
fn hero_x(host: &Host, game: &Mover) -> f64 {
    let hero = game.hero.expect("spawned");
    let at = host.world().get::<Transform>(hero).expect("placed");
    at.translation.x
}

#[test]
fn a_frame_runs_its_fixed_steps_then_its_update_then_the_commands() {
    let mut game = Mover::default();
    let mut host = host(&mut game);
    host.control_mut().send(place_hero(10.0)).expect("room");
    host.frame(&mut game, STEP * 2);
    assert_eq!(game.phases, ["step 0", "step 1", "update 2"]);
    assert_eq!(
        hero_x(&host, &game),
        10.0,
        "sent before the frame, seen as it ends"
    );
    host.frame(&mut game, STEP);
    assert!(host.control().refused().is_empty());
    assert_eq!(game.phases[3..], ["step 10", "update 11"]);
}

/// Sends, in its update, a command that moves the hero, as a menu does.
struct Menu;

impl Simulation for Menu {
    fn start(
        &mut self,
        _ctx: &mut SimulationContext<'_>,
        world: &mut World,
    ) -> Result<(), AppError> {
        let hero = world.spawn_keyed("hero")?;
        world.insert(hero, Transform::IDENTITY);
        Ok(())
    }

    fn update(&mut self, ctx: &mut SimulationContext<'_>, world: &World) {
        assert!(world.transforms_are_computed(), "nothing moved yet");
        ctx.send(place_hero(3.0)).expect("room");
    }
}

/// What the presentation then reads is what the frame's commands left, game time paused or not, its
/// transforms computed after them.
#[test]
fn a_command_that_the_update_sends_shows_in_its_frame_even_paused() {
    for paused in [false, true] {
        let mut host = host(&mut Menu);
        if paused {
            host.control_mut().pause();
        }
        host.world_mut().update_transforms();
        host.frame(&mut Menu, STEP / 2);
        let world = host.world();
        let hero = world.find(&"hero".parse().expect("an identity"));
        let hero = hero.expect("spawned");
        // Out of a step, it is drawn there at once.
        let alpha = host.control().time().game().alpha();
        let drawn = world.interpolated_transform(hero, alpha).expect("placed");
        assert_eq!(drawn.translation.x, 3.0, "paused: {paused}");
        assert!(
            world.transforms_are_computed(),
            "after the commands: {paused}"
        );
    }
}

#[test]
fn the_commands_of_the_engine_and_of_the_game_apply_in_the_order_sent() {
    let mut game = Mover::default();
    let mut host = host(&mut game);
    host.frame(&mut game, STEP * 3);
    let restart = GameCommand::new(&Order::Restart);
    let control = host.control_mut();
    control.send(place_hero(8.0)).expect("room");
    control.send(restart.clone()).expect("room");
    host.frame(&mut game, Duration::ZERO);
    assert_eq!(hero_x(&host, &game), 0.0, "moved, then started again");
    host.control_mut().send(restart).expect("room");
    host.control_mut().send(place_hero(8.0)).expect("room");
    host.frame(&mut game, Duration::ZERO);
    assert_eq!(hero_x(&host, &game), 8.0, "started again, then moved");
    // One that the game does not know is refused, and numbered by the steps that ran before it.
    let unknown = GameCommand::new(&Unknown::Fly);
    host.control_mut().send(unknown.clone()).expect("room");
    host.frame(&mut game, STEP);
    let [refused] = host.control().refused() else {
        panic!("one refused: {:?}", host.control().refused());
    };
    assert_eq!(refused.command, RunCommand::Game(unknown));
    assert_eq!(refused.step, 4);
    assert!(
        refused.error.to_string().contains("Fly"),
        "{}",
        refused.error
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
    let refused = host.control().refused().iter();
    let refused: Vec<&RunCommand> = refused.map(|refused| &refused.command).collect();
    assert_eq!(refused, [&RunCommand::World(nobody)]);
    assert_eq!(
        hero_x(&host, &game),
        4.0,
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
    fn apply(
        &mut self,
        _: &mut SimulationContext<'_>,
        _: &mut World,
        command: &Command,
    ) -> Result<(), AppError> {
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
        .map(|refused| format!("{}: {}", refused.command, refused.error))
        .collect();
    assert_eq!(refused, ["SetProperty nobody: nobody is here"]);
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

const WALK: Action = Action::new("walk");
const LOOK: Action = Action::new("look");

/// Records what each step and each update reads of [`WALK`] and [`LOOK`].
#[derive(Default)]
struct Reader {
    /// In each step: where in it WALK came to be held, whether it is held at its end, the look at
    /// its end, and whether its input came.
    steps: Vec<(Option<f32>, bool, f32, bool)>,
    /// In each update: whether WALK was pressed, whether it is held, and the look.
    updates: Vec<(bool, bool, f32)>,
}

impl Simulation for Reader {
    fn fixed_step(&mut self, ctx: &mut StepContext<'_>, _world: &mut World) {
        let input = ctx.input();
        self.steps.push((
            input.pressed_at(WALK),
            input.held(WALK),
            input.value(LOOK),
            input.came(),
        ));
    }

    fn update(&mut self, ctx: &mut SimulationContext<'_>, _world: &World) {
        let input = ctx.input();
        self.updates
            .push((input.pressed(WALK), input.held(WALK), input.value(LOOK)));
    }
}

#[test]
fn each_step_reads_the_input_of_its_own_span_of_time_with_its_place_in_it() {
    let mut game = Reader::default();
    let mut host = host(&mut game);
    // Three steps in a frame: pressed in the second, let go in the third.
    let input = host.input_mut();
    input.set_after(WALK, 1.0, Duration::from_micros(12_500));
    input.set_after(LOOK, 2.0, Duration::from_millis(15));
    input.set_after(WALK, 0.0, Duration::from_millis(24));
    host.frame(&mut game, STEP * 3);
    assert_eq!(
        game.steps,
        [
            (None, false, 0.0, true),
            (Some(0.25), true, 2.0, true),
            (None, false, 2.0, true)
        ]
    );
    assert_eq!(game.updates, [(true, false, 2.0)]);
}

#[test]
fn an_input_is_pressed_in_one_step_alone_whatever_the_frames() {
    let mut game = Reader::default();
    let mut host = host(&mut game);
    // Frames of four milliseconds: a step in the third, the fifth and the eighth.
    let frame = Duration::from_millis(4);
    host.frame(&mut game, frame);
    host.input_mut().set(WALK, 1.0);
    for _ in 0..7 {
        host.frame(&mut game, frame);
    }
    let pressed: Vec<bool> = game.steps.iter().map(|step| step.0.is_some()).collect();
    assert_eq!(pressed, [true, false, false]);
    assert!(game.steps.iter().all(|step| step.1), "{:?}", game.steps);
    let pressed: Vec<bool> = game.updates.iter().map(|update| update.0).collect();
    assert_eq!(pressed.iter().filter(|pressed| **pressed).count(), 1);
    assert!(pressed[1], "in the frame that follows it");
}

/// What comes while game time is paused waits for the next step; the image's look follows at once.
#[test]
fn paused_the_image_reads_the_input_at_once_and_the_next_step_reads_it_later() {
    let mut game = Reader::default();
    let mut host = host(&mut game);
    host.control_mut().pause();
    host.input_mut().set(WALK, 1.0);
    host.input_mut().turn(LOOK, 1.0);
    host.frame(&mut game, Duration::from_millis(100));
    host.frame(&mut game, Duration::from_millis(100));
    assert!(game.steps.is_empty());
    assert_eq!(game.updates, [(true, true, 0.1), (false, true, 0.2)]);
    host.control_mut().step();
    host.frame(&mut game, Duration::ZERO);
    assert_eq!(game.steps, [(Some(0.0), true, 0.2, true)]);
}

#[test]
fn a_look_turns_at_real_time_the_same_whatever_the_frames() {
    // Turned from 5 ms to 45 ms at half the speed of game time, read as each step ends.
    let run = |frame: Duration| {
        let mut game = Reader::default();
        let mut host = host(&mut game);
        host.control_mut().set_speed(0.5);
        let mut start = Duration::ZERO;
        while start < STEP * 10 {
            for (at, rate) in [(5, 2.0), (45, 0.0)] {
                let at = Duration::from_millis(at);
                if (start..start + frame).contains(&at) {
                    host.input_mut().turn_after(LOOK, rate, at - start);
                }
            }
            host.frame(&mut game, frame);
            start += frame;
        }
        let looks: Vec<f32> = game.steps.iter().map(|step| step.2).collect();
        looks
    };
    let looks = run(Duration::from_millis(50));
    let expected = [0.03, 0.07, 0.08, 0.08, 0.08];
    assert_eq!(looks.len(), expected.len());
    for (look, expected) in looks.iter().zip(expected) {
        assert!((look - expected).abs() < 1e-6, "{looks:?}");
    }
    for millis in [1, 2, 4, 5, 10, 25] {
        assert_eq!(run(Duration::from_millis(millis)), looks, "{millis} ms");
    }
}

/// At any speed, frames of any length, even or not, give each step the same input to the bit: a
/// frame's share of game time, rounded, would add up otherwise.
#[test]
fn one_script_gives_the_steps_the_same_input_at_any_speed_and_rate_of_images() {
    let whole = Duration::from_secs(5);
    let run = |speed: f64, frames: &[u64]| {
        let mut game = Reader::default();
        let mut host = Host::new(&HostConfig::default());
        host.start(&mut game).expect("it starts");
        host.control_mut().set_speed(speed);
        let (mut start, mut frames) = (Duration::ZERO, frames.iter().cycle());
        while start < whole {
            let frame = Duration::from_nanos(*frames.next().expect("a cycle"));
            let frame = frame.min(whole - start);
            for (nanos, pressed) in [(1_234_567_891, 1.0), (1_300_000_003, 0.0)] {
                let at = Duration::from_nanos(nanos);
                if (start..start + frame).contains(&at) {
                    host.input_mut().set_after(WALK, pressed, at - start);
                    let turn = f32::from(pressed > 0.0) * 1.7;
                    host.input_mut().turn_after(LOOK, turn, at - start);
                }
            }
            host.frame(&mut game, frame);
            start += frame;
        }
        game.steps
    };
    for speed in [0.25, 0.3, 0.5, 1.0, 1.7, 4.0] {
        let at_40 = run(speed, &[25_000_000]);
        let steps = whole.as_secs_f64() * speed * 60.0;
        assert!((at_40.len() as f64 - steps).abs() <= 1.0, "{}", at_40.len());
        assert_eq!(at_40.iter().filter(|step| step.0.is_some()).count(), 1);
        for frames in [&[4_166_667][..], &[3_999_999, 4_311_113, 4_190_001]] {
            assert_eq!(run(speed, frames), at_40, "speed {speed}, {frames:?}");
        }
    }
}

/// At a speed below 1, a step may be due a few nanoseconds before it ends, by rounding: a frame
/// that ends there gives it the look that a longer one does, that of its end.
#[test]
fn a_frame_that_ends_as_a_step_is_due_gives_it_the_look_of_its_end() {
    let looks = |frames: &[u64]| {
        let mut game = Reader::default();
        let mut host = Host::new(&HostConfig::default());
        host.start(&mut game).expect("it starts");
        host.control_mut().set_speed(0.1);
        host.input_mut().turn(LOOK, 1.8);
        for nanos in frames {
            host.frame(&mut game, Duration::from_nanos(*nanos));
        }
        game.steps.iter().map(|step| step.2).collect::<Vec<f32>>()
    };
    // The first step is due at 166 666 665 ns, and ends at 166 666 670.
    let due = looks(&[100_000_000, 66_666_665]);
    assert_eq!(due.len(), 1);
    assert_eq!(due, looks(&[100_000_000, 80_000_000]));
}

/// Nothing pressed and nothing heard are two things.
#[test]
fn a_step_knows_an_input_that_did_not_come_from_one_that_did_not_change() {
    let mut game = Reader::default();
    let mut host = host(&mut game);
    host.input_mut().set(WALK, 1.0);
    host.frame(&mut game, STEP);
    host.input_mut().nothing_came();
    host.frame(&mut game, STEP / 2);
    host.frame(&mut game, STEP / 2);
    host.frame(&mut game, STEP);
    let came: Vec<bool> = game.steps.iter().map(|step| step.3).collect();
    assert_eq!(came, [true, false, true]);
    assert!(
        game.steps.iter().all(|step| step.1),
        "what stood is guessed"
    );
}

/// An input set from within the run holds for the image at once, and for the next step.
#[test]
fn an_input_set_by_the_game_stands_until_the_player_changes_it() {
    let mut game = Reader::default();
    let mut host = host(&mut game);
    host.input_mut().turn(LOOK, 1.0);
    host.frame(&mut game, STEP);
    host.control_mut().set_input(LOOK, 3.0);
    assert_eq!(host.control().input().value(LOOK), 3.0);
    host.frame(&mut game, STEP);
    let looks: Vec<f32> = game.steps.iter().map(|step| step.2).collect();
    assert!((looks[0] - 0.01).abs() < 1e-6, "{looks:?}");
    assert!(
        (looks[1] - 3.01).abs() < 1e-6,
        "it goes on turning: {looks:?}"
    );
}

/// Takes what arrives, and records the step that took it.
#[derive(Default)]
struct Receiver {
    taken: Vec<(u64, String, u32)>,
}

impl Simulation for Receiver {
    fn arrived(&mut self, ctx: &mut StepContext<'_>, world: &mut World, arrival: Arrival) {
        let number = *arrival.value.downcast::<u32>().expect("a number");
        let made = world.spawn_keyed(&arrival.name).expect("a key");
        self.taken.push((ctx.steps(), arrival.name, number));
        world.insert(made, Transform::IDENTITY);
    }

    fn fixed_step(&mut self, _ctx: &mut StepContext<'_>, world: &mut World) {
        if let Some(region) = world.find(&"region".parse().expect("an identity")) {
            world
                .get_mut::<Transform>(region)
                .expect("placed")
                .translation
                .x += 1.0;
        }
    }
}

#[test]
fn what_the_background_made_is_taken_as_a_step_begins_and_waits_while_none_runs() {
    let mut game = Receiver::default();
    let mut host = host(&mut game);
    host.frame(&mut game, STEP);
    host.control_mut().pause();
    let arrivals = host.control().arrivals();
    std::thread::spawn(move || {
        arrivals.send("region", 7_u32).expect("room");
        arrivals.send("path", 8_u32).expect("room");
    })
    .join()
    .expect("sent");
    assert!(host.take_wake(), "it asks for a frame");
    host.frame(&mut game, STEP);
    assert!(game.taken.is_empty(), "no step runs");
    host.control_mut().resume();
    host.frame(&mut game, STEP * 2);
    let taken = [(1, "region".to_owned(), 7), (1, "path".to_owned(), 8)];
    assert_eq!(game.taken, taken);
    // There as the step begins, it is drawn between its two places.
    let region = host.world().find(&"region".parse().expect("an identity"));
    let region = region.expect("made");
    let drawn = host.world().interpolated_transform(region, 0.5);
    assert_eq!(drawn.expect("placed").translation.x, 1.5);
}

/// Holds game time until its region arrives, as a game does while a zone loads.
struct Loader(Receiver);

impl Simulation for Loader {
    fn start(&mut self, ctx: &mut SimulationContext<'_>, _: &mut World) -> Result<(), AppError> {
        ctx.arrivals().send("region", 7_u32).expect("room");
        Ok(())
    }

    fn arrived(&mut self, ctx: &mut StepContext<'_>, world: &mut World, arrival: Arrival) {
        self.0.arrived(ctx, world, arrival);
    }
}

#[test]
fn what_a_game_holds_game_time_for_arrives_while_it_does() {
    let mut game = Loader(Receiver::default());
    let mut host = host(&mut game);
    host.control_mut().hold(true);
    host.frame(&mut game, STEP);
    assert_eq!(game.0.taken, [(0, "region".to_owned(), 7)]);
    assert_eq!(host.control().time().game().steps(), 0);
}

/// Asks to stop, or fails, in its second step.
struct Ender {
    steps: u32,
}

impl Simulation for Ender {
    fn fixed_step(&mut self, ctx: &mut StepContext<'_>, _: &mut World) {
        self.steps += 1;
        if self.steps == 2 {
            ctx.request_exit();
        }
    }
}

#[test]
fn the_step_that_ends_the_run_is_its_last_whatever_the_frames() {
    for frame in [STEP, STEP * 5] {
        let mut game = Ender { steps: 0 };
        let mut host = host(&mut game);
        while host.ending().is_none() {
            host.frame(&mut game, frame);
        }
        assert_eq!(game.steps, 2);
        assert_eq!(host.control().time().game().steps(), 2);
    }
}

#[test]
fn past_its_bound_what_the_background_made_is_handed_back() {
    let host = host(&mut ());
    let arrivals = host.control().arrivals();
    for _ in 0..MAX_ARRIVALS {
        arrivals.send("region", ()).expect("room");
    }
    let refused = arrivals.send("region", 9_u32).expect_err("no room");
    assert_eq!(refused.value.downcast_ref::<u32>(), Some(&9));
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
    assert_eq!(*full.0, place_hero(-1.0).into());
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
    // A command that waits asks for the frame that applies it.
    host.control_mut().send(place_hero(1.0)).expect("room");
    assert!(host.take_frame_request());
    host.frame(&mut (), STEP);
    // The updates of that frame ran before it was applied: they follow what it changed in the next.
    assert!(host.take_frame_request());
    host.frame(&mut (), STEP);
    assert!(!host.take_frame_request());
}
