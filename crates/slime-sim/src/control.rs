//! The control of a run: its times, its queue of commands and its stop, which a presentation, a
//! tool or a test acts on between two frames.

use std::fmt;

use slime_world::Command;

use crate::simulation::AppError;
use crate::time::{FrameTime, GameClock, Time};
use crate::wake::{Stopper, Waker};

/// The most commands that wait for the next frame ([`Control::send`]): more than a person or a menu
/// asks within one frame. It stops a sender that never ends; it bounds neither the time that a frame
/// takes to apply them, which is each command's, nor the memory that they hold.
pub const MAX_COMMANDS: usize = 4096;

/// A command that [`Control::send`] refused, since [`MAX_COMMANDS`] wait already. It hands the
/// command back, to send it again once a frame ran, or to tell who asked.
#[derive(thiserror::Error)]
#[error("{MAX_COMMANDS} commands wait for the next frame already: one more is refused")]
pub struct QueueFull(pub Box<Command>);

/// The command by its kind and its entity, without the value that it gives, as every agent reads the
/// log, where an `expect` writes this.
impl fmt::Debug for QueueFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "QueueFull({} {})", self.0.kind(), self.0.entity())
    }
}

/// What acts on a run from outside its simulation, a presentation, a tool or a test
/// ([`Host::control_mut`](crate::Host::control_mut)): both times, game time's speed and pause, the
/// commands that change the world, and the run's stop.
#[derive(Debug)]
pub struct Control {
    pub(crate) time: Time,
    pub(crate) clock: GameClock,
    /// The commands sent since the last frame's start, at most [`MAX_COMMANDS`].
    commands: Vec<Command>,
    /// How many commands were refused since the last frame's start, the queue being full.
    past_the_bound: u64,
    /// The commands that the simulation refused at this frame's start, and why.
    refused: Vec<(Command, AppError)>,
    /// Why the run ends, the first reason.
    pub(crate) ending: Option<Ending>,
    /// The error passed to [`Control::exit_with_error`].
    pub(crate) error: Option<AppError>,
    /// What stops the run, and wakes it, from other threads.
    pub(crate) stopper: Stopper,
    /// Whether the program asked for another frame since the run last looked.
    pub(crate) frame_requested: bool,
}

/// Why a run ends ([`Host::ending`](crate::Host::ending)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Ending {
    /// The game asked for it ([`Control::request_exit`]).
    Requested,
    /// The game failed ([`Control::exit_with_error`]).
    Failed,
    /// What drives the host decided it ([`Host::end`](crate::Host::end)).
    Driver,
    /// Another thread stopped the run ([`Stopper::stop`]), and nothing else ended it before.
    Stopped,
}

impl Control {
    pub(crate) fn new(clock: GameClock) -> Self {
        Self {
            time: Time::default(),
            clock,
            commands: Vec::new(),
            past_the_bound: 0,
            refused: Vec::new(),
            ending: None,
            error: None,
            stopper: Stopper::default(),
            frame_requested: false,
        }
    }

    /// Begins a frame of `real` time: sets both times, and returns how many fixed steps to run.
    pub(crate) fn begin_frame(&mut self, real: FrameTime) -> u32 {
        let (steps, delta, alpha) = self.clock.advance(real.delta());
        self.time.real = real;
        let game = &mut self.time.game;
        (game.step, game.delta, game.alpha) = (self.clock.step(), delta, alpha);
        steps
    }

    /// The commands queued, in their order, which the frame that begins applies; forgets those
    /// refused in the last one.
    pub(crate) fn take_commands(&mut self) -> Vec<Command> {
        self.refused.clear();
        if self.past_the_bound > 0 {
            let refused = std::mem::take(&mut self.past_the_bound);
            tracing::warn!(
                refused,
                "commands are refused: {MAX_COMMANDS} waited for this frame already"
            );
        }
        std::mem::take(&mut self.commands)
    }

    /// Keeps `command`, which the simulation refused because of `error`.
    pub(crate) fn refuse(&mut self, command: Command, error: AppError) {
        // Neither the value that it gives nor the error, which may quote it, as every agent reads
        // the log: `Control::refused` says why.
        let (kind, entity) = (command.kind(), command.entity());
        tracing::warn!(kind, %entity, "a command is refused");
        self.refused.push((command, error));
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
    /// [`HostConfig::max_fixed_steps_per_frame`](crate::HostConfig::max_fixed_steps_per_frame) in a
    /// frame.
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
    /// as asked for, at most
    /// [`HostConfig::max_fixed_steps_per_frame`](crate::HostConfig::max_fixed_steps_per_frame) per
    /// frame. While game time runs, it does nothing.
    pub fn step(&mut self) {
        self.ask_steps(1);
    }

    /// While game time is paused, asks for `steps` more fixed steps, as many calls to
    /// [`step`](Self::step) would.
    pub fn ask_steps(&mut self, steps: u32) {
        self.clock.ask_steps(steps);
    }

    /// The steps asked for while paused that no frame has run yet.
    pub fn steps_asked(&self) -> u32 {
        self.clock.asked()
    }

    /// Queues `command`, which the host applies at the start of the next frame, after those sent
    /// before it, or before the simulation stops when no frame comes: how what reads the world
    /// without writing it, a presentation or a tool, changes it
    /// (`docs/adr/0107-the-execution-model.md`).
    ///
    /// # Errors
    ///
    /// [`QueueFull`], which hands the command back, when [`MAX_COMMANDS`] wait already. It never
    /// waits for room: the frame that makes room runs on the thread that sends. The next frame logs
    /// how many were refused.
    pub fn send(&mut self, command: Command) -> Result<(), QueueFull> {
        if self.commands.len() >= MAX_COMMANDS {
            self.past_the_bound += 1;
            return Err(QueueFull(Box::new(command)));
        }
        self.commands.push(command);
        Ok(())
    }

    /// The commands that the simulation refused at this frame's start
    /// ([`Simulation::apply`](crate::Simulation::apply)), and why, in their order: each is logged
    /// as a warning too. One that the queue refused is not among them: [`send`](Self::send) said
    /// so.
    pub fn refused(&self) -> &[(Command, AppError)] {
        &self.refused
    }

    /// Asks the run to stop. The current frame finishes, then the simulation's
    /// [`stop`](crate::Simulation::stop) is called. Asking more than once has no further effect.
    pub fn request_exit(&mut self) {
        self.ending.get_or_insert(Ending::Requested);
    }

    /// Stops the run because of `error`, which its driver takes
    /// ([`Host::take_error`](crate::Host::take_error)): how a game fails in a method that returns
    /// no error. The run stops as after [`request_exit`](Self::request_exit). A `stop` can call it
    /// too, and so fail a run that stopped for another reason. The first error is kept; a later one
    /// is logged as an error.
    pub fn exit_with_error(&mut self, error: impl Into<AppError>) {
        let error = error.into();
        if self.error.is_some() {
            tracing::error!("the application failed again: {error}");
        } else {
            self.error = Some(error);
        }
        self.ending.get_or_insert(Ending::Failed);
    }

    /// Whether the run is going to stop: the game or the driver decided so
    /// ([`Host::ending`](crate::Host::ending)), or a [`Stopper`] stopped it, which shows here at
    /// once, even during a `start` or in the middle of a frame, so that a long loading or a long
    /// update that checks it can stop early.
    pub fn exit_requested(&self) -> bool {
        self.ending.is_some() || self.stopper.stopped()
    }

    /// What stops the run from another thread, as a termination signal does.
    pub fn stopper(&self) -> Stopper {
        self.stopper.clone()
    }

    /// The run's [`Waker`], with which another thread asks it for a frame: a load that ended.
    pub fn waker(&self) -> Waker {
        self.stopper.waker().clone()
    }

    /// Asks for another frame, in a run whose frames run on demand: what the program changed, or
    /// asked of another part, shows or is answered then. Any other run runs its frames anyway.
    pub fn request_frame(&mut self) {
        self.frame_requested = true;
    }
}
