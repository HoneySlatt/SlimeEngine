//! The host: what runs a game's simulation, and owns its world, its times, its input and the
//! commands queued for it
//! (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`).

use std::path::Path;
use std::time::Duration;

use slime_world::World;

use crate::command::{Arrivals, RunCommand};
use crate::control::{Control, Ending, QueueFull};
use crate::input::{Action, Input, InputQueue, Span};
use crate::simulation::{AppError, Simulation};
use crate::time::{FixedStep, FrameClock, GameClock, Time};
use crate::wake::{Stopper, Waker};

/// How a [`Host`] cuts time into frames and fixed steps.
///
/// ```
/// use std::time::Duration;
/// use slime_sim::HostConfig;
///
/// let slow = HostConfig { fixed_step: Duration::from_millis(100), ..HostConfig::default() };
/// assert_eq!(slow.max_fixed_steps_per_frame, 8);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostConfig {
    /// The duration of one fixed step of game time, at every speed. Default: 1/60 s, rounded to
    /// 16 666 667 ns.
    pub fixed_step: Duration,
    /// The largest number of fixed steps run in one frame; the rest is dropped. Default: 8.
    pub max_fixed_steps_per_frame: u32,
    /// The longest time one frame can represent. Default: 250 ms.
    pub max_frame_delta: Duration,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            fixed_step: Duration::from_nanos(16_666_667),
            max_fixed_steps_per_frame: 8,
            max_frame_delta: Duration::from_millis(250),
        }
    }
}

/// One run of a game's [`Simulation`], as a value
/// (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`): it owns
/// the world, real time and game time, the input and the commands queued, and runs a frame's steps,
/// its logic and its commands. A game's program runs it through `slime_app::run`, which adds the
/// window, the GPU and the presentation; a test, a server or a tool drives it itself: it gives the
/// game's actions their values ([`Host::input_mut`]), pauses and steps it, sends it commands
/// ([`Host::control_mut`]), and runs its frames ([`Host::frame`]).
///
/// A process holds as many hosts as it wants, on one thread or on several: they share nothing that
/// changes what one of them computes, and none hears of a termination signal by itself
/// ([`Control::stopper`]).
///
/// A frame ([`Host::frame`]) runs four phases, in this order, those of the seven of
/// `docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md` that need
/// neither a window nor an image:
///
/// - *steps* ([`Host::steps`]): the input that came since the last frame is placed in the steps
///   that it falls in; then, once per fixed step of game time due, the simulation takes what the
///   background made ([`Simulation::arrived`]) and runs [`Simulation::fixed_step`], the world told
///   before and after it ([`World::begin_fixed_step`], [`World::end_fixed_step`]);
/// - *logic* ([`Host::update`]): the simulation's [`Simulation::update`], which reads the world;
/// - *commands* ([`Host::apply_commands`]): those queued ([`Control::send`]), in the order they
///   came, game time paused or not;
/// - *transforms* ([`Host::settle`]): the world's global transforms computed, so that a
///   presentation reads them at the cost of a lookup.
///
/// `slime_app::run` runs them one by one, the presentation's logic before the simulation's and a
/// tool's requests after the commands, then draws the world, which nothing changes any more.
pub struct Host {
    world: World,
    control: Control,
    clock: FrameClock,
}

impl Host {
    /// A host of an empty world, whose frames and fixed steps follow `config`. Game time runs at a
    /// speed of 1.
    ///
    /// # Panics
    ///
    /// If a field of `config` is zero.
    pub fn new(config: &HostConfig) -> Self {
        let fixed = FixedStep::new(config.fixed_step, config.max_fixed_steps_per_frame);
        Self {
            world: World::new(),
            control: Control::new(GameClock::new(fixed)),
            clock: FrameClock::new(config.max_frame_delta),
        }
    }

    /// The game's world.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The game's world, which who drives the host changes between frames, as at the start of one.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// Where who drives the host gives the game's actions their values, for the frames to come.
    pub fn input_mut(&mut self) -> &mut InputQueue {
        &mut self.control.input
    }

    /// The run's control: both times, game time's speed and pause, the commands, the run's stop.
    pub fn control(&self) -> &Control {
        &self.control
    }

    /// The run's control, to pause, slow down and step game time, to send commands, or to stop.
    pub fn control_mut(&mut self) -> &mut Control {
        &mut self.control
    }

    /// The world, read only, with the run's control: what a presentation receives, which reads the
    /// one and acts on the other.
    pub fn world_and_control(&mut self) -> (&World, &mut Control) {
        (&self.world, &mut self.control)
    }

    /// Starts `simulation`: its [`Simulation::start`].
    ///
    /// # Errors
    ///
    /// The simulation's, when it cannot start.
    pub fn start(&mut self, simulation: &mut (impl Simulation + ?Sized)) -> Result<(), AppError> {
        let (mut ctx, world) = self.simulation_context();
        simulation.start(&mut ctx, world)
    }

    /// Runs a frame of `simulation` that represents `real` time: its [`steps`](Self::steps), its
    /// [`update`](Self::update), its [commands](Self::apply_commands) and its
    /// [transforms](Self::settle), as [`Host`] says.
    pub fn frame(&mut self, simulation: &mut (impl Simulation + ?Sized), real: Duration) {
        self.steps(simulation, real);
        self.update(simulation);
        self.apply_commands(simulation);
        self.settle();
    }

    /// Begins a frame that represents `real` time, limited to the longest frame: places the input
    /// that came, and runs the fixed steps that game time holds. Each is a `trace`-level profiling
    /// span named `fixed_step`.
    pub fn steps(&mut self, simulation: &mut (impl Simulation + ?Sized), real: Duration) {
        let started = self.clock.elapsed();
        let real = self.clock.advance(real);
        let control = &mut self.control;
        let span = Span {
            step: control.time.game.steps,
            into: control.clock.place_in_step(),
            length: control.clock.step(),
            speed: control.clock.speed(),
            runs: control.clock.runs(),
            run: control.clock.run(),
        };
        control
            .input
            .begin_frame(real.delta(), real.elapsed(), &span);
        let due = control.begin_frame(real);
        if due > 0 && !span.runs {
            self.control.input.carry_turning();
        }
        // A game that holds game time until something arrives runs no step to take it.
        if due == 0 && self.control.held() {
            self.hand_over(simulation);
        }
        let ending = self.control.ending;
        let mut ran = 0;
        for index in 0..due {
            let _span = tracing::trace_span!("fixed_step").entered();
            let ends = started.saturating_add(span.step_end(index, real.delta()));
            let steps = self.control.time.game.steps;
            self.control.input.begin_step(steps, ends, span.pace());
            self.hand_over(simulation);
            self.world.begin_fixed_step();
            let (mut ctx, world) = self.step_context();
            simulation.fixed_step(&mut ctx, world);
            self.world.end_fixed_step();
            self.control.time.game.steps += 1;
            ran += 1;
            // The step that ends the run is its last, however many the frame holds.
            if self.control.ending != ending {
                break;
            }
        }
        let game = &self.control.time.game;
        let position = (game.steps, game.alpha as f32);
        let dropped = span.place(real.delta()).0 > game.steps;
        self.control.input.end_steps(ran, position, dropped);
    }

    /// Gives `simulation` what the background made for the run.
    fn hand_over(&mut self, simulation: &mut (impl Simulation + ?Sized)) {
        for arrival in self.control.take_arrivals() {
            let (mut ctx, world) = self.step_context();
            simulation.arrived(&mut ctx, world, arrival);
        }
    }

    /// Runs the simulation's logic for the frame, its [`Simulation::update`], in a `trace`-level
    /// profiling span named `update`.
    pub fn update(&mut self, simulation: &mut (impl Simulation + ?Sized)) {
        let _span = tracing::trace_span!("update").entered();
        let mut ctx = SimulationContext {
            control: &mut self.control,
        };
        simulation.update(&mut ctx, &self.world);
    }

    /// Applies the commands queued ([`Control::send`]), in their order, through `simulation`
    /// ([`Simulation::apply`], [`Simulation::command`]), in a `trace`-level profiling span named
    /// `commands`, and keeps those that it refuses, with why, in place of the last frame's
    /// ([`Control::refused`]). A command that a command sends waits for the next frame. Commands
    /// ask for that frame, in a run whose frames run on demand: the updates ran before them, and
    /// follow there what they changed.
    pub fn apply_commands(&mut self, simulation: &mut (impl Simulation + ?Sized)) {
        let _span = tracing::trace_span!("commands").entered();
        let commands = self.control.take_commands();
        if !commands.is_empty() {
            self.control.request_frame();
        }
        for command in commands {
            if let Err(error) = self.carry_out(simulation, &command) {
                self.control.refuse(command, error);
            }
        }
    }

    /// Carries out `command` between two steps, at once, through `simulation`: what the queue does
    /// with each of its commands, and a tool with one whose answer it waits for.
    ///
    /// # Errors
    ///
    /// Why the simulation refused it.
    pub fn carry_out(
        &mut self,
        simulation: &mut (impl Simulation + ?Sized),
        command: &RunCommand,
    ) -> Result<(), AppError> {
        let (mut ctx, world) = self.simulation_context();
        match command {
            RunCommand::World(command) => simulation.apply(&mut ctx, world, command),
            RunCommand::Game(command) => simulation.command(&mut ctx, world, command),
        }
    }

    /// Ends what the frame changes in the world: computes its global transforms
    /// ([`World::update_transforms`]), after the steps and the commands, so that the presentation
    /// reads them at the cost of a lookup.
    pub fn settle(&mut self) {
        let _span = tracing::trace_span!("transforms").entered();
        self.world.update_transforms();
    }

    /// Puts back in `simulation` what `file` holds, between two steps: its [`Simulation::load`].
    ///
    /// # Errors
    ///
    /// The simulation's, when it does not take the file.
    pub fn load(
        &mut self,
        simulation: &mut (impl Simulation + ?Sized),
        file: &Path,
    ) -> Result<(), AppError> {
        let (mut ctx, world) = self.simulation_context();
        simulation.load(&mut ctx, world, file)
    }

    /// Stops `simulation`, whose driver then takes the error of a run that failed
    /// ([`take_error`](Self::take_error)): applies the commands still queued, which no frame will,
    /// then calls its [`Simulation::stop`], so that what it saves holds them. A host catches no
    /// panic: after one in [`Host::start`] or a frame, its driver does not call this, as
    /// `slime_app::run` does not
    /// (`docs/adr/0298-a-panic-ends-a-run-without-stop-the-same-rule-in-both-hosts.md`).
    pub fn stop(&mut self, simulation: &mut (impl Simulation + ?Sized)) {
        if self.control.has_commands() {
            self.apply_commands(simulation);
        }
        let (mut ctx, world) = self.simulation_context();
        simulation.stop(&mut ctx, world);
    }

    /// Ends the run for a reason of its driver's, a window closed: whether it is the first reason,
    /// the game's or the driver's earlier one being kept; a [`Stopper`]'s stop gives way to it. The
    /// driver finishes the frame in progress, then calls [`stop`](Self::stop).
    pub fn end(&mut self) -> bool {
        let first = self.control.ending.is_none();
        self.control.ending.get_or_insert(Ending::Driver);
        first
    }

    /// Why the run ends, or none while it goes on: the first reason that the game or the driver
    /// gave, else [`Ending::Stopped`] once a [`Stopper`] stopped it. What a driver reads before each
    /// frame, and once it gives a reason runs no other.
    pub fn ending(&self) -> Option<Ending> {
        let stopped = || self.control.stopper.stopped().then_some(Ending::Stopped);
        self.control.ending.or_else(stopped)
    }

    /// The error passed to [`Control::exit_with_error`], which the run's driver takes.
    pub fn take_error(&mut self) -> Option<AppError> {
        self.control.error.take()
    }

    /// Drops `steps` of the steps asked for and not run yet ([`Control::ask_steps`]), all of them
    /// past their count, as when the tool that asked for them goes.
    pub fn drop_steps(&mut self, steps: u32) {
        self.control.clock.drop_steps(steps);
    }

    /// Whether the program asked for another frame ([`Control::request_frame`]) since the last
    /// call, which forgets it, or sent commands that wait for one: what the driver of a run on
    /// demand reads.
    pub fn take_frame_request(&mut self) -> bool {
        std::mem::take(&mut self.control.frame_requested) || self.control.has_commands()
    }

    /// Whether another thread asked for a frame ([`Waker::wake`]) since the last call, which
    /// forgets it.
    pub fn take_wake(&self) -> bool {
        self.control.stopper.waker().take()
    }

    /// Waits until another thread asks for a frame or stops the run, unless one did already since
    /// [`take_wake`](Self::take_wake): how a driver without a window rests.
    pub fn wait_for_wake(&self) {
        self.control.stopper.waker().wait();
    }

    /// Wakes `window` too at each wake from now on: the event loop in which a driver with a window
    /// rests. A run has one: a second is ignored.
    pub fn set_window_waker(&self, window: std::task::Waker) {
        self.control.stopper.waker().set_window(window);
    }

    /// What the simulation receives with the world between two steps.
    fn simulation_context(&mut self) -> (SimulationContext<'_>, &mut World) {
        let ctx = SimulationContext {
            control: &mut self.control,
        };
        (ctx, &mut self.world)
    }

    /// What the simulation receives with the world in a step.
    fn step_context(&mut self) -> (StepContext<'_>, &mut World) {
        let ctx = StepContext {
            control: &mut self.control,
        };
        (ctx, &mut self.world)
    }
}

/// What the host gives a [`Simulation`] with the world in a fixed step: the step's own input and
/// time, and the run's stop. It gives neither real time, nor the place of the image between two
/// steps, nor a queue of commands: a step that read them would differ from one machine to another,
/// and one that changes the world writes it.
pub struct StepContext<'a> {
    control: &'a mut Control,
}

impl StepContext<'_> {
    /// The input that falls in this step's span of time, with each change's place in it.
    pub fn input(&self) -> &Input {
        self.control.input.step()
    }

    /// The duration of a fixed step, the same for the whole run
    /// ([`HostConfig::fixed_step`]).
    pub fn step(&self) -> Duration {
        self.control.time.game.step()
    }

    /// The step's index: how many ran before it.
    pub fn steps(&self) -> u64 {
        self.control.time.game.steps()
    }

    /// The game time that the steps before this one covered.
    pub fn elapsed(&self) -> Duration {
        self.control.time.game.elapsed()
    }

    /// Asks the host to stop: [`Control::request_exit`].
    pub fn request_exit(&mut self) {
        self.control.request_exit();
    }

    /// Stops the run because of `error`: [`Control::exit_with_error`].
    pub fn exit_with_error(&mut self, error: impl Into<AppError>) {
        self.control.exit_with_error(error);
    }
}

/// What the host gives a [`Simulation`] with the world outside a step: the frame's input, both
/// times, the queue of commands, the run's stop, its waker and its requests for frames. It holds no
/// GPU and no window.
pub struct SimulationContext<'a> {
    control: &'a mut Control,
}

impl SimulationContext<'_> {
    /// The input as the image has it: [`Control::input`].
    pub fn input(&self) -> &Input {
        self.control.input()
    }

    /// Gives `action` the value `value` from here on: [`Control::set_input`].
    pub fn set_input(&mut self, action: Action, value: f32) {
        self.control.set_input(action, value);
    }

    /// Queues `command`, applied before the frame's image: [`Control::send`].
    ///
    /// # Errors
    ///
    /// [`QueueFull`], which hands the command back.
    pub fn send(&mut self, command: impl Into<RunCommand>) -> Result<(), QueueFull> {
        self.control.send(command)
    }

    /// What hands the simulation what work in the background made: [`Control::arrivals`].
    pub fn arrivals(&self) -> Arrivals {
        self.control.arrivals()
    }

    /// Real time and game time, as this point of the frame has them.
    pub fn time(&self) -> &Time {
        self.control.time()
    }

    /// Asks the host to stop: [`Control::request_exit`].
    pub fn request_exit(&mut self) {
        self.control.request_exit();
    }

    /// Stops the run because of `error`: [`Control::exit_with_error`].
    pub fn exit_with_error(&mut self, error: impl Into<AppError>) {
        self.control.exit_with_error(error);
    }

    /// Whether the run is going to stop: [`Control::exit_requested`].
    pub fn exit_requested(&self) -> bool {
        self.control.exit_requested()
    }

    /// What stops the run from another thread: [`Control::stopper`].
    pub fn stopper(&self) -> Stopper {
        self.control.stopper()
    }

    /// The run's [`Waker`]: [`Control::waker`].
    pub fn waker(&self) -> Waker {
        self.control.waker()
    }

    /// Asks for another frame, in a run whose frames run on demand: [`Control::request_frame`].
    pub fn request_frame(&mut self) {
        self.control.request_frame();
    }
}
