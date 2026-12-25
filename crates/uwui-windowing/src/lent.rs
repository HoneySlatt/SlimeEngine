//! The host lent to the system's own calls, for a platform whose system calls the layer back from
//! within its wait: Win32's procedures, AppKit's delegates and run. Part of the core, tested here
//! on a fake host.
//!
//! Three rules hold together, whatever the platform: the host is reached only while the wait lends
//! it; a call of the host's never runs within another; and a panic, which must not unwind through
//! the system's frames, is held until the wait has its thread back, the host asked nothing more
//! meanwhile.

#![expect(
    unsafe_code,
    reason = "the system's calls reach the host by a pointer, which no lifetime follows there"
)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::resume_unwind;
use std::ptr::NonNull;

use crate::running::Turn;

/// The host while a platform's wait lends it, and the panic held for that wait.
#[derive(Default)]
pub(crate) struct Lent {
    /// Set by [`during`](Self::during) alone, for as long as it borrows the host.
    host: Cell<Option<NonNull<dyn Turn>>>,
    /// Whether a call of the host's runs.
    called: Cell<bool>,
    panic: RefCell<Option<Box<dyn Any + Send>>>,
}

impl Lent {
    /// Lends `host` while `wait` runs: [`call`](Self::call) reaches it from within.
    pub(crate) fn during<R>(&self, host: &mut dyn Turn, wait: impl FnOnce() -> R) -> R {
        /// Puts back, as it is dropped, a panic's unwinding included, what was lent before.
        struct Back<'a>(&'a Lent, Option<NonNull<dyn Turn>>);
        impl Drop for Back<'_> {
            fn drop(&mut self) {
                self.0.host.set(self.1);
            }
        }
        // SAFETY: the two types differ by the lifetime alone. The pointer leaves the cell before
        // `host`'s borrow ends, `Back` seeing to it, and only `call` reads it.
        let lent: NonNull<dyn Turn> = unsafe {
            std::mem::transmute::<NonNull<dyn Turn + '_>, NonNull<dyn Turn>>(NonNull::from(host))
        };
        let _back = Back(self, self.host.replace(Some(lent)));
        wait()
    }

    /// Calls the host by `call`: none while no wait lends it, while a call of it runs already, or
    /// while a panic is held.
    pub(crate) fn call<R>(&self, call: impl FnOnce(&mut dyn Turn) -> R) -> Option<R> {
        /// The host's call runs, until this is dropped, a panic's unwinding included.
        struct Called<'a>(&'a Cell<bool>);
        impl Drop for Called<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        if !self.ready() {
            return None;
        }
        let mut host = self.host.get()?;
        self.called.set(true);
        let _called = Called(&self.called);
        // SAFETY: `during` borrows the host for as long as the cell holds it, and uses it not
        // meanwhile; this call returns before it does, being made from within its `wait` on the
        // one thread that a `Cell` allows; no other call holds the host, `called` being unset.
        Some(call(unsafe { host.as_mut() }))
    }

    /// Whether [`call`](Self::call) would reach the host.
    pub(crate) fn ready(&self) -> bool {
        self.host.get().is_some() && !self.called.get() && !self.panicked()
    }

    /// Whether a call of the host's runs.
    #[cfg_attr(
        windows,
        allow(
            dead_code,
            reason = "only macOS' layer does work after a turn, never within one"
        )
    )]
    pub(crate) fn called(&self) -> bool {
        self.called.get()
    }

    /// Holds a panic caught at the system's call, unless one is held already: whether it is the
    /// first.
    pub(crate) fn hold(&self, payload: Box<dyn Any + Send>) -> bool {
        let mut held = self.panic.borrow_mut();
        let first = held.is_none();
        if first {
            *held = Some(payload);
        }
        first
    }

    /// Whether a panic is held.
    pub(crate) fn panicked(&self) -> bool {
        self.panic.borrow().is_some()
    }

    /// Resumes the panic held, if one is: for the layer's wait, once it has its thread back.
    pub(crate) fn resume(&self) {
        if let Some(payload) = self.take() {
            resume_unwind(payload);
        }
    }

    /// The panic held, held no more.
    pub(crate) fn take(&self) -> Option<Box<dyn Any + Send>> {
        self.panic.take()
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;
    use crate::{Control, Happened, Region, WindowId, running};

    /// A host that counts its session's ends.
    #[derive(Default)]
    struct Host(i32);

    impl Turn for Host {
        fn turn(&mut self, _: &mut dyn running::Platform, _: Happened) -> Control {
            Control::Exit
        }
        fn session_ends(&mut self) -> i32 {
            self.0 += 1;
            self.0
        }
        fn point(&mut self, _: WindowId, _: [f32; 2]) -> Region {
            Region::Client
        }
    }

    fn end(lent: &Lent) -> Option<i32> {
        lent.call(|host| host.session_ends())
    }

    #[test]
    fn the_host_is_reached_within_the_wait_alone_and_never_within_its_own_call() {
        let lent = Lent::default();
        let mut host = Host::default();
        assert_eq!(end(&lent), None, "no wait lends it");
        lent.during(&mut host, || {
            assert_eq!(end(&lent), Some(1));
            let within = lent.call(|_| (lent.called(), end(&lent)));
            assert_eq!(within, Some((true, None)));
            assert!(!lent.called(), "its call ended");
            assert_eq!(end(&lent), Some(2));
        });
        assert_eq!(end(&lent), None, "the wait ended");
        assert_eq!(host.0, 2);
    }

    #[test]
    fn a_panic_held_keeps_the_host_out_of_reach_until_it_is_resumed() {
        let lent = Lent::default();
        let mut host = Host::default();
        let waited = catch_unwind(AssertUnwindSafe(|| {
            lent.during(&mut host, || {
                let payload = catch_unwind(AssertUnwindSafe(|| {
                    lent.call(|_| panic!("the host's own"));
                }))
                .expect_err("the host panics");
                assert!(!lent.called(), "its call ended as it unwound");
                assert!(lent.hold(payload));
                assert!(!lent.hold(Box::new("a second")), "the first is kept");
                assert_eq!(end(&lent), None);
                lent.resume();
            });
        }));
        let payload = waited.expect_err("the panic goes on from the wait");
        assert_eq!(payload.downcast_ref(), Some(&"the host's own"));
        assert!(!lent.ready(), "the wait that unwound lends it no more");
        lent.during(&mut host, || assert_eq!(end(&lent), Some(1)));
    }
}
