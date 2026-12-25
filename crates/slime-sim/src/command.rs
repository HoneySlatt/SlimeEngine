//! What a run is asked to do to its world between two steps: a command of the engine's or of the
//! game's own, and what work in the background made for it
//! (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`).

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use slime_reflect::{Reflect, ReflectError, Value};
use slime_world::Command;

use crate::simulation::AppError;
use crate::wake::Waker;

/// The most things made in the background that wait for a step ([`Arrivals::send`]).
pub const MAX_ARRIVALS: usize = 1024;

/// A command of a game's own, which its simulation carries out
/// ([`Simulation::command`](crate::Simulation::command)): what no command of the engine's says, as
/// a run started again, which may replace the whole world. A game declares its commands as one
/// enum, each variant a command with its data; this holds one as plain data, which a file can hold.
///
/// ```
/// use slime_reflect::Reflect;
/// use slime_sim::GameCommand;
///
/// #[derive(Debug, PartialEq, Reflect)]
/// #[reflect(name = "chapel::Order")]
/// enum Order {
///     Restart,
///     Travel { to: String },
/// }
///
/// let travel = GameCommand::new(&Order::Travel { to: "chapel".to_owned() });
/// assert_eq!(travel.name(), "Travel");
/// assert_eq!(travel.read::<Order>().expect("one"), Order::Travel { to: "chapel".to_owned() });
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct GameCommand(Value);

impl GameCommand {
    /// `command`, a value of the enum of the game's commands.
    pub fn new(command: &impl Reflect) -> Self {
        Self(command.to_value())
    }

    /// The command as `T`, the enum of the game's commands.
    ///
    /// # Errors
    ///
    /// When `T` has no such command, or it does not hold that data.
    pub fn read<T: Reflect>(&self) -> Result<T, ReflectError> {
        T::from_value(&self.0)
    }

    /// The command's name, its variant's: what the log says of it.
    pub fn name(&self) -> &str {
        match &self.0 {
            Value::Enum(name, _) => name,
            other => other.kind(),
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
            Self::Game(command) => f.write_str(command.name()),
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
/// found, which it takes between two steps ([`Simulation::arrived`](crate::Simulation::arrived)).
pub struct Arrival {
    /// What it is, by the name that the game gives it: `region 12 7`.
    pub name: String,
    /// The value made.
    pub value: Box<dyn Any + Send>,
}

impl fmt::Debug for Arrival {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Arrival({})", self.name)
    }
}

/// Hands a run, from any thread, what work in the background made for it: given to the simulation
/// as the next step begins, in the order sent, never within a step; or in the next frame while the
/// game holds game time ([`Control::hold`](crate::Control::hold)), as it may until what it waits
/// for arrives. While game time is paused, it waits. Clones reach the same run;
/// [`Control::arrivals`](crate::Control::arrivals) gives the run's.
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
    pub fn send(&self, name: impl Into<String>, value: impl Any + Send) -> Result<(), Arrival> {
        let arrival = Arrival {
            name: name.into(),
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
