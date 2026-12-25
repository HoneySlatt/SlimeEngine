//! The host: what runs a game's simulation, and owns its world, its times, its input and the
//! commands queued for it (`docs/adr/0107-the-execution-model.md`).

use std::time::Duration;

use slime_world::World;

use crate::control::{Control, Ending};
use crate::input::Input;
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

/// One run of a game's [`Simulation`], as a value (`docs/adr/0107-the-execution-model.md`,
/// `docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`): it owns
/// the world, real time and game time, the input and the commands queued, and runs the first four
/// phases of each frame. A game's program runs it through `slime_app::run`, which adds the window,
/// the GPU and the presentation; a test, a server or a tool drives it itself: it presses and
/// releases its keys ([`Host::input_mut`]), pauses and steps it, sends it commands
/// ([`Host::control_mut`]), and runs its frames ([`Host::frame`]).
///
/// A process holds as many hosts as it wants, on one thread or on several: they share nothing that
/// changes what one of them computes, and none hears of a termination signal by itself
/// ([`Control::stopper`]).
///
/// A frame ([`Host::frame`]) runs, in this order:
///
/// 1. *start*: the host applies the commands queued since the last frame ([`Control::send`]), in
///    the order they came; the input holds what came since the last frame;
/// 2. *fixed steps*: the simulation's [`Simulation::fixed_step`], once per fixed step of game time
///    due, the world told before and after each ([`World::begin_fixed_step`],
///    [`World::end_fixed_step`]);
/// 3. *update*: the simulation's [`Simulation::update`];
/// 4. *transforms*: the world's global transforms computed ([`World::update_transforms`]), so that
///    a presentation reads them at the cost of a lookup.
///
/// It then ends the input's frame ([`Input::end_frame`]). `slime_app::run` adds phases 5 and 6, the
/// presentation's extraction and rendering, which read the world without writing it.
pub struct Host {
    world: World,
    input: Input,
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
            input: Input::default(),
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

    /// The input that the simulation reads.
    pub fn input(&self) -> &Input {
        &self.input
    }

    /// The input, whose keys and buttons who drives the host presses and releases between frames.
    pub fn input_mut(&mut self) -> &mut Input {
        &mut self.input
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

    /// Runs the first four phases of a frame of `simulation` that represents `real` time, limited
    /// to the longest frame: the commands queued, the fixed steps that game time holds, the update
    /// and the world's transforms, as [`Host`] says. Each fixed step is a `trace`-level profiling
    /// span named `fixed_step`, and the update with the transforms one named `update`.
    pub fn frame(&mut self, simulation: &mut (impl Simulation + ?Sized), real: Duration) {
        let real = self.clock.advance(real);
        self.apply_commands(simulation);
        for _ in 0..self.control.begin_frame(real) {
            let _span = tracing::trace_span!("fixed_step").entered();
            self.world.begin_fixed_step();
            let (mut ctx, world) = self.simulation_context();
            simulation.fixed_step(&mut ctx, world);
            self.world.end_fixed_step();
            self.control.time.game.steps += 1;
        }
        {
            let _span = tracing::trace_span!("update").entered();
            let (mut ctx, world) = self.simulation_context();
            simulation.update(&mut ctx, world);
            // So that the presentation reads the transforms that the update changed at the cost of
            // a lookup.
            self.world.update_transforms();
        }
        self.input.end_frame();
    }

    /// Stops `simulation`, whose driver then takes the error of a run that failed
    /// ([`take_error`](Self::take_error)): applies the commands queued since the last frame, which no frame will,
    /// then calls its [`Simulation::stop`], so that what it saves holds them. A host catches no
    /// panic: after one in [`Host::start`] or a frame, its driver does not call this, as
    /// `slime_app::run` does not
    /// (`docs/adr/0298-a-panic-ends-a-run-without-stop-the-same-rule-in-both-hosts.md`).
    pub fn stop(&mut self, simulation: &mut (impl Simulation + ?Sized)) {
        self.apply_commands(simulation);
        let (mut ctx, world) = self.simulation_context();
        simulation.stop(&mut ctx, world);
    }

    /// Ends the run for a reason of its driver's, a window closed: whether it is the first reason,
    /// the game's or the driver's earlier one being kept; a [`Stopper`]'s stop gives way to it. The driver finishes the frame in progress, then calls
    /// [`stop`](Self::stop).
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
    /// call, which forgets it: what the driver of a run on demand reads.
    pub fn take_frame_request(&mut self) -> bool {
        std::mem::take(&mut self.control.frame_requested)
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

    /// Applies the commands queued since the last frame, in their order, through `simulation`
    /// ([`Simulation::apply`]), and keeps those that it refuses, with why, in place of the last
    /// frame's.
    fn apply_commands(&mut self, simulation: &mut (impl Simulation + ?Sized)) {
        for command in self.control.take_commands() {
            if let Err(error) = simulation.apply(&mut self.world, &command) {
                self.control.refuse(command, error);
            }
        }
    }

    /// What the simulation receives with the world.
    fn simulation_context(&mut self) -> (SimulationContext<'_>, &mut World) {
        let ctx = SimulationContext {
            input: &self.input,
            control: &mut self.control,
        };
        (ctx, &mut self.world)
    }
}

/// What the host gives a [`Simulation`] with the world: the input, both times, the run's stop, its
/// waker and its requests for frames. It holds no GPU and no window.
pub struct SimulationContext<'a> {
    input: &'a Input,
    control: &'a mut Control,
}

impl SimulationContext<'_> {
    /// The keys and mouse buttons held, and those pressed and released since the last frame.
    pub fn input(&self) -> &Input {
        self.input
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
