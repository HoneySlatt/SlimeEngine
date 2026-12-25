//! The runs in progress in the process, which what the whole process hears stops: a termination
//! signal, and the end of the tool that started the program. A run is a value that shares nothing
//! with another
//! (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`):
//! [`run`](crate::run) names its own here, and [`slime_sim::Stopper`] reaches it.

use std::sync::{Mutex, PoisonError};

use slime_sim::Stopper;

/// The runs in progress, each by its number, and the number of the next.
struct Runs {
    next: u64,
    in_progress: Vec<(u64, Stopper)>,
}

static RUNS: Mutex<Runs> = Mutex::new(Runs {
    next: 0,
    in_progress: Vec::new(),
});

/// A run named among those in progress, until this is dropped.
#[derive(Debug)]
pub(crate) struct InProgress {
    number: u64,
}

impl InProgress {
    /// Names the run that `stopper` stops. One that begins once the process was asked to stop is
    /// stopped at once.
    pub(crate) fn new(stopper: Stopper) -> Self {
        let number = {
            let mut runs = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
            let number = runs.next;
            runs.next += 1;
            runs.in_progress.push((number, stopper.clone()));
            number
        };
        // Read once the run is named: what comes meanwhile finds it there, or is read here.
        if crate::signal::received() || tool_ended() {
            stopper.stop();
        }
        Self { number }
    }
}

impl Drop for InProgress {
    fn drop(&mut self) {
        let mut runs = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
        runs.in_progress
            .retain(|(number, _)| *number != self.number);
    }
}

/// Stops every run in progress, once what asked for it is recorded where [`InProgress::new`] reads
/// it.
pub(crate) fn stop_all() {
    let runs = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
    for (_, stopper) in &runs.in_progress {
        stopper.stop();
    }
}

/// Whether the tool that started the program with a token ended, with the development channel.
pub(crate) fn tool_ended() -> bool {
    #[cfg(feature = "development")]
    return crate::channel::tool_ended();
    #[cfg(not(feature = "development"))]
    false
}

#[cfg(test)]
mod tests {
    use slime_sim::{Host, HostConfig};

    use super::*;

    /// A run that ended leaves the list, which would grow with each run of the process otherwise.
    #[test]
    fn an_ended_run_leaves_the_list() {
        let run = InProgress::new(Host::new(&HostConfig::default()).control().stopper());
        let number = run.number;
        let named = || {
            let runs = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
            runs.in_progress.iter().any(|(other, _)| *other == number)
        };
        assert!(named());
        drop(run);
        assert!(!named());
    }
}
