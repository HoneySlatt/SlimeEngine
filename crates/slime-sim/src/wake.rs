//! What other threads ask of a run: a frame, through its [`Waker`], or its stop, through its
//! [`Stopper`] (`docs/adr/0156-the-editors-window-and-its-operations.md`,
//! `docs/adr/0187-a-hidden-window-at-rest.md`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::task::Wake;

/// Asks a run for a frame from any thread: a load or a cook that ended, a request that came. A run
/// whose frames run on demand (`slime_app::AppConfig::on_demand`) runs one soon after, paced as its
/// frames are, and so does one whose window holds its frames, hidden on Wayland or minimized on
/// Windows, after a short wait, or one whose GPU is behind, in a frame that draws nothing; any
/// other run runs its frames anyway, and a wake changes nothing for it. Clones wake the same run;
/// one that ended wakes for nothing. [`Control::waker`](crate::Control::waker) gives the run's.
#[derive(Clone, Debug, Default)]
pub struct Waker {
    inner: Arc<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// Whether a frame was asked for since the run last took the asks.
    asked: Mutex<bool>,
    /// Notified at each wake, which a run without a window waits on.
    woken: Condvar,
    /// What else each wake wakes: the event loop that a windowed run waits in.
    window: OnceLock<std::task::Waker>,
}

impl Waker {
    /// Asks the run for a frame.
    pub fn wake(&self) {
        self.inner.wake_by_ref();
    }

    /// The same waker as the standard library's, as uwui's interface takes one from its host: each
    /// of its wakes asks the run for a frame, as [`Waker::wake`] does.
    pub fn task_waker(&self) -> std::task::Waker {
        std::task::Waker::from(Arc::clone(&self.inner))
    }

    /// Whether a frame was asked for since the last call, which forgets it: what the run's driver
    /// reads.
    pub(crate) fn take(&self) -> bool {
        std::mem::take(
            &mut *self
                .inner
                .asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// Waits until a frame is asked for, which it leaves asked, unless one was already: how a
    /// driver without a window waits.
    pub(crate) fn wait(&self) {
        let asked = self
            .inner
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        drop(
            self.inner
                .woken
                .wait_while(asked, |asked| !*asked)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    /// Wakes `window` too at each wake from now on, the event loop that a driver with a window
    /// waits in. A run has one: a second is ignored.
    pub(crate) fn set_window(&self, window: std::task::Waker) {
        let _ = self.inner.window.set(window);
    }
}

impl Wake for Inner {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.woken.notify_all();
        if let Some(window) = self.window.get() {
            window.wake_by_ref();
        }
    }
}

/// Stops one run from any thread, as a termination signal or the end of the tool that drives it
/// does: [`Control::exit_requested`](crate::Control::exit_requested) says so at once, and the run
/// is woken if it waits. Its driver then ends it once the frame in progress finishes. Clones stop
/// the same run, and no other. [`Control::stopper`](crate::Control::stopper) gives the run's.
#[derive(Clone, Debug, Default)]
pub struct Stopper {
    stopped: Arc<AtomicBool>,
    waker: Waker,
}

impl Stopper {
    /// Stops the run, for good.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        self.waker.wake();
    }

    /// Whether the run was stopped.
    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    /// The run's waker.
    pub(crate) fn waker(&self) -> &Waker {
        &self.waker
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_wake_from_another_thread_ends_the_wait_and_is_taken_once() {
        let waker = Waker::default();
        assert!(!waker.take());
        let other = waker.clone();
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            other.wake();
        });
        waker.wait();
        thread.join().expect("the thread woke the run");
        assert!(waker.take());
        assert!(!waker.take());
        // A wake before the wait ends it at once.
        waker.wake();
        waker.wait();
        assert!(waker.take());
    }

    #[test]
    fn the_interfaces_waker_asks_the_same_run() {
        let waker = Waker::default();
        let task = waker.task_waker();
        std::thread::spawn(move || task.wake())
            .join()
            .expect("the thread woke the run");
        assert!(waker.take());
        waker.task_waker().wake_by_ref();
        assert!(waker.take());
    }

    #[test]
    fn a_wake_reaches_the_window_and_a_stop_wakes() {
        let (stopper, window) = (Stopper::default(), Waker::default());
        stopper.waker().set_window(window.task_waker());
        let other = stopper.clone();
        std::thread::spawn(move || other.stop())
            .join()
            .expect("the thread stopped the run");
        assert!(stopper.stopped());
        assert!(stopper.waker().take(), "a run that waits sees it");
        assert!(window.take(), "the window's loop too");
    }
}
