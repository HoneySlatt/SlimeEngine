//! What a run is asked to do to its world between two steps: a command of the engine's or of the
//! game's own, and what work in the background made for it
//! (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`).

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use slime_reflect::Value;
use slime_world::Command;

use crate::simulation::AppError;
use crate::wake::Waker;

/// The most things made in the background that wait for a step ([`Arrivals::send`]).
pub const MAX_ARRIVALS: usize = 1024;

/// A command of a game's own, which its simulation carries out
/// ([`Simulation::command`](crate::Simulation::command)): what no command of the engine's says, as
/// a run started again, which may replace the whole world.
///
/// ```
/// use slime_reflect::Value;
/// use slime_sim::GameCommand;
///
/// const RESTART: GameCommand = GameCommand::new("restart");
/// let travel = GameCommand { data: Value::Text("chapel".to_owned()), ..GameCommand::new("travel") };
/// assert_ne!(travel, RESTART);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct GameCommand {
    /// The command's name, which the game gives: `restart`.
    pub name: &'static str,
    /// What it is given; an empty list for nothing.
    pub data: Value,
}

impl GameCommand {
    /// The command named `name`, given nothing.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            data: Value::List(Vec::new()),
        }
    }
}

/// A command sent to a run ([`Control::send`](crate::Control::send)).
#[derive(Clone, Debug, PartialEq)]
pub enum RunCommand {
    /// One of the engine's, on the world: a property set, an entity made or destroyed.
    World(Command),
    /// One of the game's own.
    Game(GameCommand),
}

impl From<Command> for RunCommand {
    fn from(command: Command) -> Self {
        Self::World(command)
    }
}

impl From<GameCommand> for RunCommand {
    fn from(command: GameCommand) -> Self {
        Self::Game(command)
    }
}

/// The command by its name and its entity, without the values that it gives, as every agent reads
/// the log.
impl fmt::Display for RunCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::World(command) => write!(f, "{} {}", command.kind(), command.entity()),
            Self::Game(command) => f.write_str(command.name),
        }
    }
}

/// A command that the simulation refused ([`Control::refused`](crate::Control::refused)).
#[derive(Debug)]
pub struct Refused {
    /// The command.
    pub command: RunCommand,
    /// How many fixed steps had run before it: its place in the run.
    pub step: u64,
    /// Why, as the simulation said.
    pub error: AppError,
}

/// What work in the background made for the simulation, a region read from the disk or a path
/// found, which it takes as a step begins ([`Simulation::arrived`](crate::Simulation::arrived)).
pub struct Arrival {
    /// What it is, by the name that the game gives it.
    pub name: &'static str,
    /// The value made.
    pub value: Box<dyn Any + Send>,
}

impl fmt::Debug for Arrival {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Arrival({})", self.name)
    }
}

/// Hands a run, from any thread, what work in the background made for it: given to the simulation as
/// the next step begins, in the order sent, never within a step, nor while no step runs. Clones
/// reach the same run; [`Control::arrivals`](crate::Control::arrivals) gives the run's.
#[derive(Clone, Debug)]
pub struct Arrivals {
    waiting: Arc<Mutex<VecDeque<Arrival>>>,
    waker: Waker,
}

impl Arrivals {
    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            waiting: Arc::default(),
            waker,
        }
    }

    /// Hands `value` over as `name`, and asks the run for a frame.
    ///
    /// # Errors
    ///
    /// Handed back when [`MAX_ARRIVALS`] wait already, as in a run paused for long. It never waits
    /// for room.
    pub fn send(&self, name: &'static str, value: impl Any + Send) -> Result<(), Arrival> {
        let arrival = Arrival {
            name,
            value: Box::new(value),
        };
        {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            if waiting.len() >= MAX_ARRIVALS {
                return Err(arrival);
            }
            waiting.push_back(arrival);
        }
        self.waker.wake();
        Ok(())
    }

    /// What waits, in its order.
    pub(crate) fn take(&self) -> VecDeque<Arrival> {
        std::mem::take(&mut *self.waiting.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
