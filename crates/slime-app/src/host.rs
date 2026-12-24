//! The host: what runs a game's simulation, and owns its world, its times, its input and the
//! commands queued for it (`docs/adr/0107-the-execution-model.md`).

#[cfg(feature = "development")]
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use slime_gfx::{GfxError, Gpu, TextureFormat};
use slime_platform::{Input, Window};
use slime_world::{Command, World};

use crate::app::AppConfig;
use crate::error::AppError;
use crate::game::Simulation;
use crate::signal;
use crate::time::{FixedStep, FrameClock, GameClock, Time};
use crate::wake::Waker;

/// What runs a game's [`Simulation`] (`docs/adr/0107-the-execution-model.md`): it owns the world,
/// real time and game time, the input and the commands queued, and runs the first four phases of
/// each frame. The game's program runs it through [`run`](crate::run), which adds the window, the
/// GPU and the presentation; a test, and one day a dedicated server, drive it themselves: they
/// press and release its keys ([`Host::input_mut`]), pause and step it, send it commands
/// ([`Host::context_mut`]), and run its frames ([`Host::frame`]), without a GPU.
///
/// A frame ([`Host::frame`]) runs, in this order:
///
/// 1. *start*: the host applies the commands queued since the last frame ([`Context::send`]), in
///    the order they came; the input holds what came since the last frame;
/// 2. *fixed steps*: the simulation's [`Simulation::fixed_step`], once per fixed step of game time
///    due, the world told before and after each ([`World::begin_fixed_step`],
///    [`World::end_fixed_step`]);
/// 3. *update*: the simulation's [`Simulation::update`];
/// 4. *transforms*: the world's global transforms computed ([`World::update_transforms`]), so that
///    the presentation reads them at the cost of a lookup.
///
/// It then ends the input's frame ([`Input::end_frame`]). [`run`](crate::run) adds phases 5 and 6,
/// the presentation's extraction and rendering, which read the world without writing it.
pub struct Host {
    pub(crate) world: World,
    input: Input,
    pub(crate) context: Context,
    clock: FrameClock,
}

impl Host {
    /// A host of an empty world, whose frames and fixed steps follow `config`: its fixed step, its
    /// most fixed steps per frame and its longest frame. Game time runs at a speed of 1.
    ///
    /// # Panics
    ///
    /// If `config.fixed_step`, `config.max_fixed_steps_per_frame` or `config.max_frame_delta` is
    /// zero.
    pub fn new(config: &AppConfig) -> Self {
        let fixed = FixedStep::new(config.fixed_step, config.max_fixed_steps_per_frame);
        Self {
            world: World::new(),
            input: Input::default(),
            context: Context::new(GameClock::new(fixed), config.on_demand),
            clock: FrameClock::new(config.max_frame_delta),
        }
    }

    /// The game's world.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The game's world, which the host changes between frames, as at the start of one.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// The input that the simulation reads.
    pub fn input(&self) -> &Input {
        &self.input
    }

    /// The input, whose keys and buttons a host without a window, such as a test, presses and
    /// releases between frames.
    pub fn input_mut(&mut self) -> &mut Input {
        &mut self.input
    }

    /// The host's context: both times, game time's speed and pause, the commands, the run's stop.
    pub fn context(&self) -> &Context {
        &self.context
    }

    /// The host's context, to pause, slow down and step game time, to send commands, or to stop.
    pub fn context_mut(&mut self) -> &mut Context {
        &mut self.context
    }

    /// Starts `simulation`: its [`Simulation::start`].
    ///
    /// # Errors
    ///
    /// The simulation's, when it cannot start.
    pub fn start(&mut self, simulation: &mut impl Simulation) -> Result<(), AppError> {
        let (mut ctx, world) = self.simulation_context();
        simulation.start(&mut ctx, world)
    }

    /// Runs the first four phases of a frame of `simulation` that represents `real` time, limited
    /// to the longest frame: the commands queued, the fixed steps that game time holds, the update
    /// and the world's transforms, as [`Host`] says. Each fixed step is a `trace`-level profiling
    /// span named `fixed_step`, and the update with the transforms one named `update`.
    pub fn frame(&mut self, simulation: &mut impl Simulation, real: Duration) {
        self.context.time.real = self.clock.advance(real);
        self.apply_commands(simulation);
        let context = &mut self.context;
        let (steps, delta, alpha) = context.clock.advance(context.time.real.delta());
        let game = &mut context.time.game;
        (game.step, game.delta, game.alpha) = (context.clock.step(), delta, alpha);
        for _ in 0..steps {
            let _span = tracing::trace_span!("fixed_step").entered();
            self.world.begin_fixed_step();
            let (mut ctx, world) = self.simulation_context();
            simulation.fixed_step(&mut ctx, world);
            self.world.end_fixed_step();
            self.context.time.game.steps += 1;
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

    /// Stops `simulation`: applies the commands queued since the last frame, which no frame will,
    /// then calls its [`Simulation::stop`], so that what it saves holds them. A host catches no
    /// panic: after one in [`Host::start`] or a frame, its driver does not call this, as
    /// [`run`](crate::run) does not
    /// (`docs/adr/0298-a-panic-ends-a-run-without-stop-the-same-rule-in-both-hosts.md`).
    pub fn stop(&mut self, simulation: &mut impl Simulation) {
        self.apply_commands(simulation);
        let (mut ctx, world) = self.simulation_context();
        simulation.stop(&mut ctx, world);
    }

    /// Applies the commands queued since the last frame, in their order, through `simulation`
    /// ([`Simulation::apply`]), and keeps those that it refuses, with why, in place of the last
    /// frame's.
    fn apply_commands(&mut self, simulation: &mut impl Simulation) {
        let context = &mut self.context;
        context.refused.clear();
        for command in std::mem::take(&mut context.commands) {
            if let Err(error) = simulation.apply(&mut self.world, &command) {
                // Neither the value that it gives nor the error, which may quote it, as every agent
                // reads the log: `Context::refused` says why.
                let (kind, entity) = (command.kind(), command.entity());
                tracing::warn!(kind, %entity, "a command is refused");
                context.refused.push((command, error));
            }
        }
    }

    /// What the simulation receives with the world.
    fn simulation_context(&mut self) -> (SimulationContext<'_>, &mut World) {
        let ctx = SimulationContext {
            input: &self.input,
            time: &self.context.time,
            exit: &mut self.context.exit,
            waker: &self.context.waker,
            frame_requested: &mut self.context.frame_requested,
        };
        (ctx, &mut self.world)
    }
}

/// What the host gives a [`Simulation`] with the world: the input, both times, the run's stop, its
/// waker and its requests for frames. It holds no GPU and no window.
pub struct SimulationContext<'a> {
    input: &'a Input,
    time: &'a Time,
    exit: &'a mut Exit,
    waker: &'a Waker,
    frame_requested: &'a mut bool,
}

impl SimulationContext<'_> {
    /// The keys and mouse buttons held, and those pressed and released since the last frame.
    pub fn input(&self) -> &Input {
        self.input
    }

    /// Real time and game time, as this point of the frame has them.
    pub fn time(&self) -> &Time {
        self.time
    }

    /// Asks the host to stop: [`Context::request_exit`].
    pub fn request_exit(&mut self) {
        self.exit.because(ExitReason::Requested);
    }

    /// Stops the run because of `error`: [`Context::exit_with_error`], for which a simulation, with
    /// no GPU, meets no loss of a device.
    pub fn exit_with_error(&mut self, error: impl Into<AppError>) {
        self.exit.fail(error.into());
    }

    /// Whether the run is going to stop: [`Context::exit_requested`].
    pub fn exit_requested(&self) -> bool {
        self.exit.requested()
    }

    /// The run's [`Waker`]: [`Context::waker`].
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Asks for another frame, in a run whose frames run on demand: [`Context::request_frame`].
    pub fn request_frame(&mut self) {
        *self.frame_requested = true;
    }
}

/// What the host gives a presentation, and whoever drives it: the window and the GPU when it has
/// them, both times, game time's speed and pause, the commands that change the world, and the
/// run's stop. The world is given apart, read only, to the presentation's methods that may read it.
#[derive(Debug)]
pub struct Context {
    window: Option<Window>,
    gpu: Option<Gpu>,
    surface_format: Option<TextureFormat>,
    exit: Exit,
    pub(crate) time: Time,
    clock: GameClock,
    /// The commands sent since the last frame's start.
    commands: Vec<Command>,
    /// The commands that the simulation refused at this frame's start, and why.
    refused: Vec<(Command, AppError)>,
    /// Wakes the run from other threads.
    waker: Waker,
    /// Whether the program asked for another frame since the run last looked.
    frame_requested: bool,
    /// The earliest time at which the program asked for a frame since the run last looked.
    frame_due: Option<Instant>,
    /// Whether frames run only when something asks for one: `AppConfig::on_demand`, then as the
    /// program sets it.
    on_demand: bool,
    /// Whether the program asked the window's surface given up at the end of this frame.
    lose_surface: bool,
    /// Whether the program asked to listen for agents, or to stop, since the run last looked.
    #[cfg(feature = "development")]
    agents_asked: Option<bool>,
    /// Whether the run's channel asks the person about the agents that come.
    #[cfg(feature = "development")]
    agents_listening: bool,
    /// The last agents that acted on the presentation's interface, the latest last, each once, at
    /// most [`ACTING_AGENTS`].
    #[cfg(feature = "development")]
    acting: VecDeque<slime_channel::Agent>,
}

/// How many agents that acted on the interface the context keeps the names of. An act is read by
/// the presentation in the frame that takes it, or soon after, and a run has a few agents at once:
/// far more than can wait to be named.
#[cfg(feature = "development")]
const ACTING_AGENTS: usize = 64;

impl Context {
    fn new(clock: GameClock, on_demand: bool) -> Self {
        Self {
            window: None,
            gpu: None,
            surface_format: None,
            exit: Exit::default(),
            time: Time::default(),
            clock,
            commands: Vec::new(),
            refused: Vec::new(),
            waker: Waker::default(),
            frame_requested: false,
            frame_due: None,
            on_demand,
            lose_surface: false,
            #[cfg(feature = "development")]
            agents_asked: None,
            #[cfg(feature = "development")]
            agents_listening: false,
            #[cfg(feature = "development")]
            acting: VecDeque::new(),
        }
    }

    /// Whether frames run only when something asks for one
    /// ([`AppConfig::on_demand`](crate::AppConfig::on_demand)), as the program last set it.
    pub(crate) fn on_demand(&self) -> bool {
        self.on_demand
    }

    /// Makes the frames of a run with a window run only when something asks for one, or on their
    /// schedule again, once this frame ends: [`AppConfig::on_demand`](crate::AppConfig::on_demand),
    /// which the run starts with, says what asks for one. A game sets it while nothing moves on its
    /// own, as while it is paused, so that it draws nothing and none of its threads wakes
    /// (`docs/adr/0185-rest-checked-in-ci.md`); what it still moves at real time, it asks frames
    /// for ([`request_frame`](Self::request_frame), [`SimulationContext::request_frame`]). Game time
    /// advances only in the frames that run, and steps asked for while paused
    /// ([`step`](Self::step)) run in frames of their own.
    pub fn set_on_demand(&mut self, on_demand: bool) {
        self.on_demand = on_demand;
    }

    /// Asks for another frame, in a run whose frames run on demand
    /// ([`AppConfig::on_demand`](crate::AppConfig::on_demand)): what the program changed, or
    /// asked of another part, shows or is answered then. Any other run runs its frames anyway.
    pub fn request_frame(&mut self) {
        self.frame_requested = true;
    }

    /// Whether the program asked for another frame since the last call, which forgets it.
    pub(crate) fn take_frame_request(&mut self) -> bool {
        std::mem::take(&mut self.frame_requested)
    }

    /// Asks for a frame at `at`, or as soon as can be once it has passed, in a run with a window
    /// whose frames run on demand ([`AppConfig::on_demand`](crate::AppConfig::on_demand)): what
    /// changes then without an event, a view's new size that has held still
    /// (`slime_render::View::resize_due`), shows at that frame. Of several times asked for before
    /// a frame, the earliest holds; a frame that runs before it, for another reason, forgets it,
    /// and the program asks again if it still needs it. Any other run runs its frames anyway.
    pub fn request_frame_at(&mut self, at: Instant) {
        self.frame_due = Some(self.frame_due.map_or(at, |due| due.min(at)));
    }

    /// The time at which the program asked for a frame since the last call, which forgets it.
    pub(crate) fn take_frame_due(&mut self) -> Option<Instant> {
        self.frame_due.take()
    }

    /// The run's [`Waker`], with which another thread asks it for a frame: a load that ended.
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Listens for agents from the next frame, as the person asks through the program's own
    /// command, an operation of an editor; or stops listening. Listening, the run opens its channel
    /// for agents if it has none, and asks the person about each agent that comes, on its
    /// presentation's interface: an agent without a token or the person's grant attaches only once
    /// the person allows it. Stopped, the run asks no one; the agents attached stay until the
    /// person detaches them from the mark
    /// (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
    /// The person turns it on as the program starts with `UWUI_AGENTS=listen`.
    #[cfg(feature = "development")]
    pub fn listen_for_agents(&mut self, listen: bool) {
        self.agents_asked = Some(listen);
        self.frame_requested = true;
    }

    /// Whether the run listens for agents that the person allows, or will from the next frame
    /// ([`Context::listen_for_agents`]).
    #[cfg(feature = "development")]
    pub fn listens_for_agents(&self) -> bool {
        self.agents_asked.unwrap_or(self.agents_listening)
    }

    /// What the program asked of listening since the run last looked, taken.
    #[cfg(feature = "development")]
    pub(crate) fn take_agents_asked(&mut self) -> Option<bool> {
        self.agents_asked.take()
    }

    /// Whether the run's channel listens for agents that the person allows, as the run found it.
    #[cfg(feature = "development")]
    pub(crate) fn set_agents_listening(&mut self, listening: bool) {
        self.agents_listening = listening;
    }

    /// Who made an action that the presentation's interface emitted, by its
    /// [`origin`](uwui::action::Action::origin): the person, or the agent that acted through the
    /// development channel, by its name; none for a session that the run does not know, or no longer,
    /// whose action is then no one's rather than the person's.
    #[cfg(feature = "development")]
    pub fn author(&self, origin: uwui::action::Origin) -> Option<slime_channel::Author> {
        match origin {
            uwui::action::Origin::Person => Some(slime_channel::Author::Person),
            uwui::action::Origin::Agent(session) => self
                .acting
                .iter()
                .find(|agent| agent.session == session)
                .cloned()
                .map(slime_channel::Author::Agent),
            // An origin that uwui gained.
            _ => None,
        }
    }

    /// Keeps the name of `agent`, which acts on the presentation's interface, for
    /// [`Context::author`].
    #[cfg(feature = "development")]
    pub(crate) fn acts(&mut self, agent: &slime_channel::Agent) {
        let known = self
            .acting
            .iter()
            .position(|each| each.session == agent.session);
        let agent = known
            .and_then(|at| self.acting.remove(at))
            .unwrap_or_else(|| agent.clone());
        if self.acting.len() == ACTING_AGENTS {
            self.acting.pop_front();
        }
        self.acting.push_back(agent);
    }

    /// Gives the window's surface up at the end of this frame, as a loss that comes again each
    /// time would ([`Surface::lose`](slime_gfx::Surface::lose)): for the tests and the tools that
    /// check how a program goes on after a lost surface, as [`Gpu::lose`] does for a device. The
    /// run then holds its frames, makes the surface again after a wait, and goes on; the fourth
    /// surface given up within five minutes stops it
    /// (`docs/adr/0264-the-lifecycle-before-each-targets-size-a-lost-surface-made-again-within-a-budget-m6d5e-cut-in-two.md`).
    /// Headless, it does nothing.
    pub fn lose_surface(&mut self) {
        self.lose_surface = true;
    }

    /// Whether the program asked the surface given up since the last call, which forgets it.
    pub(crate) fn take_lose_surface(&mut self) -> bool {
        std::mem::take(&mut self.lose_surface)
    }

    /// Asks the engine to stop. The current frame finishes, then the presentation's and the
    /// simulation's `stop` are called, and [`run`](crate::run) returns. Asking more than once has
    /// no further effect.
    pub fn request_exit(&mut self) {
        self.exit.because(ExitReason::Requested);
    }

    /// Stops the run because of `error`, which [`run`](crate::run) then returns as
    /// [`RunError::App`](crate::RunError::App): this is how a game fails in a method that returns
    /// no error. The run stops as after [`request_exit`](Self::request_exit): the current frame
    /// finishes, then both `stop` methods are called. They can call it too, and so fail a run that
    /// stopped for another reason.
    ///
    /// Only the first error is returned; a later one is logged as an error. When the GPU device or
    /// the window's surface is lost as well, `run` returns the game's error, and the loss is in the
    /// log, where the engine writes it when it happens; but for an error that the loss causes.
    ///
    /// An error that is, or is caused by, the loss of the GPU device ([`GfxError::DeviceLost`]),
    /// once the device of [`Context::gpu`] is lost, does not stop the run: the loss is the run's to
    /// handle, as when the engine finds it. It opens a new device, as
    /// [`AppConfig::restore_lost_device`] asks, or stops with
    /// [`RunError::Gfx`](crate::RunError::Gfx). The error is logged at the `debug` level. An error
    /// that hides its cause, a message made of it, cannot be told from another one: it stops the
    /// run.
    pub fn exit_with_error(&mut self, error: impl Into<AppError>) {
        let error = error.into();
        if self.gpu().is_some_and(|gpu| gpu.check().is_err()) && is_device_lost(&*error) {
            tracing::debug!(
                "the application met the loss of the GPU device, which the run handles: {error}"
            );
            return;
        }
        self.exit.fail(error);
    }

    /// Whether the run is going to stop: the game requested an exit, the window was closed, the
    /// process received a termination signal, the tool that started the game with a token ended
    /// (with the `development` feature, `slime_channel::TOKEN_ENV_VAR`), the GPU device was lost
    /// and not replaced ([`AppConfig::restore_lost_device`]), or the window's surface was lost for
    /// good.
    ///
    /// A termination signal, and the end of the tool, show here as soon as they come, even during a
    /// `start` or in the middle of a frame, so that a long loading or a long update that checks it
    /// can stop early.
    /// The loss of the GPU device or of the surface is noticed only between frames.
    pub fn exit_requested(&self) -> bool {
        self.exit.requested()
    }

    /// Real time and game time, as the frame's start set them.
    pub fn time(&self) -> &Time {
        &self.time
    }

    /// The speed of game time, 1 at the start: how much game time a second of real time adds,
    /// while game time is not paused.
    pub fn speed(&self) -> f64 {
        self.clock.speed()
    }

    /// Sets the speed of game time from the next frame on: below 1 to slow the game down, above 1
    /// to hasten it. A fixed step keeps its duration, so that a simulation gives the same results
    /// at every speed: the speed changes how many steps run per second of real time, at most
    /// [`AppConfig::max_fixed_steps_per_frame`] in a frame.
    ///
    /// # Panics
    ///
    /// If `speed` is not a finite number above zero: [`pause`](Self::pause) stops game time.
    pub fn set_speed(&mut self, speed: f64) {
        self.clock.set_speed(speed);
    }

    /// Whether game time is paused.
    pub fn paused(&self) -> bool {
        self.clock.paused()
    }

    /// Pauses game time from the next frame on: no fixed step runs, but those asked for
    /// ([`step`](Self::step)). The frames go on, the simulation's update and the presentation
    /// included, on real time.
    pub fn pause(&mut self) {
        self.clock.set_paused(true);
    }

    /// Lets game time run again, at its speed, from the next frame on; the steps asked for and not
    /// run yet are dropped.
    pub fn resume(&mut self) {
        self.clock.set_paused(false);
    }

    /// Whether the program holds game time ([`hold`](Self::hold)).
    pub fn held(&self) -> bool {
        self.clock.held()
    }

    /// Holds game time from the next frame on, or lets it go, apart from the pause that the player
    /// and the tools set: held and not paused, game time stands still, as a program keeps it while
    /// it is not ready to be played, a zone that loads. A pause set meanwhile stays when the hold
    /// goes; steps asked for while paused run, held or not.
    pub fn hold(&mut self, held: bool) {
        self.clock.set_held(held);
    }

    /// While game time is paused, asks for one fixed step, which the next frame runs: as many steps
    /// as asked for, at most [`AppConfig::max_fixed_steps_per_frame`] per frame. While game time
    /// runs, it does nothing.
    pub fn step(&mut self) {
        self.clock.ask_steps(1);
    }

    /// While game time is paused, asks for `steps` more fixed steps, as many calls to
    /// [`step`](Self::step) would.
    #[cfg(feature = "development")]
    pub(crate) fn ask_steps(&mut self, steps: u32) {
        self.clock.ask_steps(steps);
    }

    /// Drops `steps` of the steps asked for and not run yet.
    #[cfg(feature = "development")]
    pub(crate) fn drop_steps(&mut self, steps: u32) {
        self.clock.drop_steps(steps);
    }

    /// The steps asked for while paused that no frame has run yet.
    pub(crate) fn steps_asked(&self) -> u32 {
        self.clock.asked()
    }

    /// Queues `command`, which the host applies at the start of the next frame, after those sent
    /// before it, or before the simulation stops when no frame comes: how what reads the world
    /// without writing it, a presentation or a tool, changes it
    /// (`docs/adr/0107-the-execution-model.md`).
    pub fn send(&mut self, command: Command) {
        self.commands.push(command);
    }

    /// The commands that the simulation refused at this frame's start ([`Simulation::apply`]), and
    /// why, in their order: each is logged as a warning too.
    pub fn refused(&self) -> &[(Command, AppError)] {
        &self.refused
    }

    /// The window of the game, or `None` when it runs headless.
    pub fn window(&self) -> Option<&Window> {
        self.window.as_ref()
    }

    /// The GPU that draws into the window, or `None` when the game runs headless: headless runs
    /// open no GPU.
    pub fn gpu(&self) -> Option<&Gpu> {
        self.gpu.as_ref()
    }

    /// The format of the window's images, which
    /// [`Presentation::render`](crate::Presentation::render) draws into, or `None` when the game
    /// runs headless. Pipelines that draw into the window are created for it.
    pub fn surface_format(&self) -> Option<TextureFormat> {
        self.surface_format
    }

    pub(crate) fn set_window(&mut self, window: Option<Window>) {
        self.window = window;
    }

    pub(crate) fn set_gpu(&mut self, gpu: Option<Gpu>, surface_format: Option<TextureFormat>) {
        self.gpu = gpu;
        self.surface_format = surface_format;
    }

    /// Takes the GPU out, with the format of the window's images.
    pub(crate) fn take_gpu(&mut self) -> Option<Gpu> {
        self.surface_format = None;
        self.gpu.take()
    }

    /// The error passed to `exit_with_error`, if there is one.
    pub(crate) fn take_error(&mut self) -> Option<AppError> {
        self.exit.error.take()
    }

    /// Records why the run stops; the first reason is kept.
    pub(crate) fn exit_because(&mut self, reason: ExitReason) {
        self.exit.because(reason);
    }

    /// Why the run stops, if it does.
    pub(crate) fn exit_reason(&self) -> Option<ExitReason> {
        self.exit.reason
    }
}

/// Whether the run stops, why, and the error it fails with.
#[derive(Debug, Default)]
struct Exit {
    reason: Option<ExitReason>,
    /// The error passed to `exit_with_error`, which `run` returns.
    error: Option<AppError>,
}

impl Exit {
    fn because(&mut self, reason: ExitReason) {
        self.reason.get_or_insert(reason);
    }

    fn fail(&mut self, error: AppError) {
        if self.error.is_some() {
            tracing::error!("the application failed again: {error}");
        } else {
            self.error = Some(error);
        }
        self.because(ExitReason::Failed);
    }

    fn requested(&self) -> bool {
        self.reason.is_some() || signal::received() || tool_ended()
    }
}

/// Whether the tool that started the game with a token ended, with the development channel.
fn tool_ended() -> bool {
    #[cfg(feature = "development")]
    return crate::channel::tool_ended();
    #[cfg(not(feature = "development"))]
    false
}

/// Whether `error`, or one of its causes, is the loss of a GPU device.
fn is_device_lost(error: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(error), |error| error.source()).any(|error| {
        matches!(
            error.downcast_ref::<GfxError>(),
            Some(GfxError::DeviceLost { .. })
        )
    })
}

/// Why a run stops before reaching its frame limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExitReason {
    Requested,
    WindowClosed,
    Signal,
    /// The tool that started the game with a token ended (`channel::tool_ended`).
    #[cfg(feature = "development")]
    ToolEnded,
    DeviceLost,
    SurfaceLost,
    Failed,
}
