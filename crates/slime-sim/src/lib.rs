#![doc = include_str!("../README.md")]

mod control;
mod host;
mod input;
mod simulation;
pub mod time;
mod wake;

pub use control::{Control, Ending, MAX_COMMANDS, QueueFull};
pub use host::{Host, HostConfig, SimulationContext};
pub use input::{Buttons, Input};
pub use simulation::{AppError, Simulation};
/// What the keys and buttons of an [`Input`] are named by.
pub use slime_input::{KeyCode, MouseButton};
pub use wake::{Stopper, Waker};

/// Which types may cross threads (`docs/ARCHITECTURE.md`, "Threads"): checked when the tests are
/// compiled.
#[cfg(test)]
mod threads {
    use super::*;

    fn send_and_sync<T: Send + Sync>() {}

    #[test]
    fn a_run_and_what_acts_on_it_can_be_shared_between_threads() {
        send_and_sync::<Host>();
        send_and_sync::<Control>();
        send_and_sync::<Input>();
        send_and_sync::<Waker>();
        send_and_sync::<Stopper>();
        send_and_sync::<QueueFull>();
    }
}
