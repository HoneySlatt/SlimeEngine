//! The application's delegate: AppKit's launch, its Quit, and the session's end; and what the
//! application refuses of AppKit before it launches.

use std::rc::{Rc, Weak};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate, NSApplicationTerminateReply};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSDictionary, NSNotification, NSNumber, NSObject,
    NSObjectProtocol, NSString, NSUserDefaults, ns_string,
};

use super::Run;

define_class!(
    // SAFETY: `NSObject` asks nothing of its subclasses; `Delegate` has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UwuiApplicationDelegate"]
    #[ivars = Weak<Run>]
    pub(super) struct Delegate;

    // SAFETY: `NSObject`'s own.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: each method's signature is the one that AppKit declares.
    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            self.on_run(|run| run.launched());
        }

        /// The host's windows are what ends its run, not AppKit's count of them.
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn ends_with_its_windows(&self, _: &NSApplication) -> bool {
            false
        }

        /// The person clicked the application's icon in the Dock, or opened it again: AppKit brings
        /// back a window minimized where none shows; the host is told where it has none.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _: &NSApplication, _: bool) -> bool {
            self.on_run(|run| run.reopened());
            true
        }

        /// The application keeps no state of AppKit's: said, for macOS warns of what does not say.
        #[unsafe(method(applicationSupportsSecureRestorableState:))]
        fn restores_securely(&self, _: &NSApplication) -> bool {
            true
        }

        /// The session's end is never refused: the host's last call, then the process ends here.
        /// Any other quit, the menu bar's or the Dock's, asks the host, whose run ends by itself if it agrees.
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            if ends_session(quit_reason()) {
                self.on_run(|run| run.session_ends());
                return NSApplicationTerminateReply::TerminateNow;
            }
            self.on_run(|run| run.quit_asked());
            NSApplicationTerminateReply::TerminateCancel
        }
    }
);

impl Delegate {
    pub(super) fn new(mtm: MainThreadMarker, run: Weak<Run>) -> Retained<Self> {
        let delegate = Self::alloc(mtm).set_ivars(run);
        // SAFETY: `NSObject`'s initializer.
        unsafe { msg_send![super(delegate), init] }
    }

    /// `act` on the run, while it lasts, its panic held by it.
    fn on_run(&self, act: impl FnOnce(&Rc<Run>)) {
        if let Some(run) = self.ivars().upgrade() {
            run.guarded(|| act(&run));
        }
    }
}

/// Has AppKit keep no state of the application's windows, asked before its first call. None of them
/// is restorable, but AppKit would still write a state 15 s and 30 s after the launch and after a
/// window closed, waking a program at rest. The setting is AppKit's own and Apple does not document
/// it: WebKit and Godot refuse the state by it too. -1 refuses as `NO` does, without a line on the
/// standard error. It is a default of this process alone: nothing is written, and the person's own
/// setting wins.
pub(super) fn keep_no_state() {
    let refused = NSNumber::new_i32(-1);
    let refused: &AnyObject = refused.as_ref();
    let defaults: Retained<NSDictionary<NSString, AnyObject>> =
        NSDictionary::from_slices(&[ns_string!("ApplePersistence")], &[refused]);
    // SAFETY: the value is a number, one of the types that the defaults hold.
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&defaults) };
}

/// Apple's code of four characters, as its Carbon headers write them.
const fn code(characters: [u8; 4]) -> u32 {
    u32::from_be_bytes(characters)
}

/// Why the system asks the application to quit, as the event that asks it says (`kAEQuitReason`);
/// 0 where it says nothing, as for a person's own Quit.
fn quit_reason() -> u32 {
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return 0;
    };
    // Declared here: the binding asks for the whole crate of Core Services, for the name of the
    // keyword's type.
    // SAFETY: the method takes a code of four characters and answers a descriptor or nothing.
    let reason: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![&*event, attributeDescriptorForKeyword: code(*b"why?")] };
    let Some(reason) = reason else {
        return 0;
    };
    // An enumeration's value; a type's, from what writes it as one.
    match reason.enumCodeValue() {
        0 => reason.typeCodeValue(),
        reason => reason,
    }
}

/// Whether a quit for `reason` is the session's end: a restart, a shutdown or a log-off, asked with
/// the system's dialog or without, or every application's quit.
fn ends_session(reason: u32) -> bool {
    [
        *b"rrst", *b"rsdn", *b"rlgo", *b"logo", *b"rest", *b"shut", *b"quia",
    ]
    .map(code)
    .contains(&reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_a_shutdown_and_a_log_off_end_the_session_and_a_persons_quit_does_not() {
        for reason in [
            b"rrst", b"rsdn", b"rlgo", b"logo", b"rest", b"shut", b"quia",
        ] {
            assert!(ends_session(code(*reason)), "{reason:?}");
        }
        assert!(!ends_session(0));
        assert!(!ends_session(code(*b"what")));
        // No event is handled now: a quit asked in the program itself has no reason.
        assert_eq!(quit_reason(), 0);
    }
}
