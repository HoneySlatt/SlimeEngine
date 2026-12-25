//! An application's run, without a platform: its interface, its windows and the calls that the
//! host makes of it, in their order. Part of the host's core, tested without a window; a platform's
//! layer drives it.

use std::error::Error;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::task::Waker;

use uwui::DocumentErrors;
use uwui::host::TargetId;
use uwui::time::{FrameShown, FrameSource, Instant};
use uwui::tree::Ui;

use crate::app::{App, Asked, Close, Look, Windows};

/// Why an application did not start.
#[derive(Debug)]
pub(crate) enum StartError {
    /// Its look's documents do not read.
    Look(DocumentErrors),
    /// Its [`App::start`] failed.
    App(Box<dyn Error>),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Look(errors) => write!(f, "{errors}"),
            Self::App(error) => write!(f, "{error}"),
        }
    }
}

impl Error for StartError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Look(_) => None,
            Self::App(error) => error.source(),
        }
    }
}

/// A value that a panic's unwinding forgets rather than drops: an application's state after a
/// panic, whose `Drop` is its code too, which may write the state that panicked
/// (`docs/adr/0306-uwuis-crash-reports-a-marker-held-by-a-lock-hours-counted-a-panic-ends-with-101.md`).
/// Dropped as any value otherwise.
pub(crate) struct Unwound<T>(Option<T>);

impl<T> Unwound<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Some(value))
    }

    /// The value, which leaves the guard.
    pub(crate) fn into_inner(mut self) -> T {
        self.0
            .take()
            .expect("an unwound value is held until it leaves")
    }
}

impl<T> Deref for Unwound<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0
            .as_ref()
            .expect("an unwound value is held until it leaves")
    }
}

impl<T> DerefMut for Unwound<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0
            .as_mut()
            .expect("an unwound value is held until it leaves")
    }
}

impl<T> Drop for Unwound<T> {
    fn drop(&mut self) {
        if std::thread::panicking()
            && let Some(value) = self.0.take()
        {
            std::mem::forget(value);
        }
    }
}

/// An application's run: its interface, its windows and the application, until it ends.
pub(crate) struct Session<A> {
    pub(crate) ui: Ui,
    pub(crate) windows: Windows,
    app: A,
    /// The run ends: the application allowed the whole program to close, or its last window
    /// closes and it does not stay open.
    ending: bool,
    /// Whether the platform leads the person back to a program without a window, which an
    /// application may then stay as ([`App::stays_open`]): macOS alone, by its Dock and its menu bar.
    may_stay: bool,
}

impl<A: App> Session<A> {
    /// Makes the interface in `look`, given `waker` and the host's time `now`, for `app` in
    /// `windows`, which [`start`](Self::start) then starts: the host holds the session before the
    /// application's first call, and a panic as the interface is made forgets the application,
    /// so that a panic never drops it.
    pub(crate) fn new(
        look: Look,
        windows: Windows,
        app: A,
        waker: Waker,
        now: Instant,
    ) -> Result<Self, StartError> {
        let app = Unwound::new(app);
        let Look {
            fonts,
            sheets,
            themes,
        } = look;
        let mut ui = Ui::new(fonts);
        // The frame that uwui draws where the platform draws no bar reads its tokens from the look.
        ui.declare_tokens(&uwui::host::WINDOW_TOKENS)
            .expect("the frame's tokens are named apart from the core's roles");
        ui.set_style(&sheets, &themes).map_err(StartError::Look)?;
        ui.set_waker(waker);
        // What the application adds as it starts, a notification, waits from the host's time,
        // not from the clock's zero.
        ui.set_frame_shown(
            TargetId::MAIN,
            FrameShown {
                at: now,
                source: FrameSource::Started,
            },
        );
        Ok(Self {
            ui,
            windows,
            app: app.into_inner(),
            ending: false,
            may_stay: cfg!(target_os = "macos"),
        })
    }

    /// Starts the application: its first call.
    pub(crate) fn start(&mut self) -> Result<(), StartError> {
        let started = self
            .app
            .start(&mut self.ui, &mut self.windows)
            .map_err(StartError::App);
        self.settle_ending();
        started
    }

    /// The system resumed after `suspended`: in the log, and in the application's queue of
    /// actions, which its next step reads.
    pub(crate) fn resumed(&mut self, suspended: std::time::Duration) {
        tracing::info!(?suspended, "the system resumed");
        self.ui.resumed(suspended);
    }

    /// The application's step, after the events that came and before the frames.
    pub(crate) fn step(&mut self) {
        self.app.step(&mut self.ui, &mut self.windows);
        self.settle_ending();
    }

    /// The person or the system asked `asked` to close: the application chooses. A window that
    /// closes already, or the whole program as the run ends, is not asked again.
    pub(crate) fn close_requested(&mut self, asked: Asked) {
        if self.ending {
            return;
        }
        if let Asked::Window(target) = asked
            && self
                .windows
                .get(target)
                .is_none_or(|window| window.closing())
        {
            return;
        }
        let answer = self
            .app
            .close_requested(&mut self.ui, &mut self.windows, asked);
        if answer == Close::Allow {
            match asked {
                Asked::Window(target) => {
                    if let Some(window) = self.windows.get_mut(target) {
                        window.close();
                    }
                }
                Asked::Application => self.ending = true,
            }
        }
        self.settle_ending();
    }

    /// The window of `target` could not open on the platform: it closes as the application's own
    /// close would.
    pub(crate) fn window_failed(&mut self, target: TargetId) {
        if let Some(window) = self.windows.get_mut(target) {
            window.close();
        }
        self.settle_ending();
    }

    /// The person opened the application again: it is told where no window stays open.
    pub(crate) fn reopened(&mut self) {
        if !self.windows.any_stays() {
            self.app.reopened(&mut self.ui, &mut self.windows);
        }
    }

    /// The run ends once no window stays open, those that open counted, unless the application
    /// stays open without one.
    fn settle_ending(&mut self) {
        self.ending |= !self.windows.any_stays() && !(self.may_stay && self.app.stays_open());
    }

    /// Whether the run ends.
    pub(crate) fn ending(&self) -> bool {
        self.ending
    }

    /// Closes the windows that close after this step, while one stays or the application does
    /// without any: each taken from the windows, told to the application
    /// ([`App::window_closed`]), its outputs served by `serve`, then its target removed from the
    /// interface. The targets closed, which the host closes on the
    /// platform, in their order. Nothing goes as the run ends: the platform closes every window,
    /// and [`stop`](Self::stop) then finds the interface whole, every window's target and roots.
    pub(crate) fn close_windows(
        &mut self,
        mut serve: impl FnMut(&mut Ui, TargetId),
    ) -> Vec<TargetId> {
        let mut closed = Vec::new();
        loop {
            self.settle_ending();
            if self.ending {
                return closed;
            }
            let Some(&target) = self.windows.closing().first() else {
                return closed;
            };
            self.windows.remove(target);
            self.app
                .window_closed(&mut self.ui, &mut self.windows, target);
            serve(&mut self.ui, target);
            self.ui.remove_target(target);
            closed.push(target);
        }
    }

    /// Ends the run: the application's last call.
    pub(crate) fn stop(&mut self) {
        self.app.stop(&mut self.ui);
    }
}

#[cfg(test)]
mod tests {
    use uwui::text::Fonts;
    use uwui::theme::StyleSheet;
    use uwui::tree::RootSettings;

    use super::*;
    use crate::app::WindowSettings;

    /// An application that writes down each call made of it.
    #[derive(Default)]
    struct Told {
        calls: Vec<String>,
        fails: bool,
        keeps: bool,
        closes_in_step: bool,
        /// Opens a second window as it starts, a root on it.
        opens_second: bool,
        /// That root.
        second_root: Option<uwui::tree::ElementId>,
        /// Stays open without a window.
        stays: bool,
    }

    impl App for &mut Told {
        fn start(&mut self, ui: &mut Ui, windows: &mut Windows) -> Result<(), Box<dyn Error>> {
            self.calls.push("start".to_owned());
            if let Some(window) = windows.get_mut(TargetId::MAIN) {
                window.set_title("started");
            }
            if self.opens_second {
                let second = windows.open(WindowSettings::new("second", "org.example.Test"));
                self.second_root = Some(ui.add_root("second", RootSettings::on(second), |s| s));
            }
            if self.fails {
                return Err("no data".into());
            }
            Ok(())
        }

        fn step(&mut self, _: &mut Ui, windows: &mut Windows) {
            self.calls.push("step".to_owned());
            if self.closes_in_step
                && let Some(window) = windows.get_mut(TargetId::MAIN)
            {
                window.close();
            }
        }

        fn close_requested(&mut self, _: &mut Ui, _: &mut Windows, asked: Asked) -> Close {
            self.calls.push(format!("close_requested {asked:?}"));
            if self.keeps {
                Close::Keep
            } else {
                Close::Allow
            }
        }

        fn window_closed(&mut self, ui: &mut Ui, windows: &mut Windows, target: TargetId) {
            let whole = self
                .second_root
                .and_then(|root| ui.root_settings(root))
                .is_some_and(|root| root.target == target);
            self.calls.push(format!(
                "window_closed {} among {}, {}",
                target.0,
                windows.len(),
                if whole { "its target whole" } else { "" }
            ));
        }

        fn stays_open(&self) -> bool {
            self.stays
        }

        fn reopened(&mut self, _: &mut Ui, windows: &mut Windows) {
            self.calls.push(format!("reopened among {}", windows.len()));
            windows.open(WindowSettings::new("again", "org.example.Test"));
        }

        fn stop(&mut self, _: &mut Ui) {
            self.calls.push("stop".to_owned());
        }
    }

    fn look() -> Look {
        Look {
            fonts: Fonts::new(),
            sheets: Vec::new(),
            themes: Vec::new(),
        }
    }

    fn windows() -> Windows {
        Windows::new(WindowSettings::new("a window", "org.example.Test"))
    }

    fn start(app: &mut Told) -> Result<Session<&mut Told>, StartError> {
        let mut session = Session::new(
            look(),
            windows(),
            app,
            Waker::noop().clone(),
            Instant::from_nanos(7),
        )?;
        session.start()?;
        Ok(session)
    }

    /// Writes down whether it was dropped.
    struct Dropped<'a>(&'a std::cell::Cell<bool>);

    impl Drop for Dropped<'_> {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    #[test]
    fn a_panics_unwinding_forgets_what_it_guards() {
        let dropped = std::cell::Cell::new(false);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guarded = Unwound::new(Dropped(&dropped));
            panic!("unwinds");
        }));
        assert!(unwound.is_err());
        assert!(!dropped.get(), "a panic's unwinding dropped the value");
        drop(Unwound::new(Dropped(&dropped)));
        assert!(dropped.get(), "a value was not dropped without a panic");
    }

    #[test]
    fn a_start_that_fails_is_reported_and_never_stopped() {
        let mut app = Told {
            fails: true,
            ..Told::default()
        };
        let error = start(&mut app).err().expect("the start fails");
        assert!(matches!(error, StartError::App(_)));
        assert_eq!(error.to_string(), "no data");
        assert_eq!(app.calls, ["start"]);
    }

    #[test]
    fn a_look_that_does_not_read_fails_the_start_before_the_application() {
        let mut app = Told::default();
        let mut look = look();
        look.sheets
            .push(StyleSheet::from_text("broken.style.kdl", "button {"));
        let error = Session::new(
            look,
            windows(),
            &mut app,
            Waker::noop().clone(),
            Instant::from_nanos(7),
        )
        .err()
        .expect("the look does not read");
        assert!(matches!(error, StartError::Look(_)));
        assert!(app.calls.is_empty());
    }

    #[test]
    fn a_close_asked_is_the_applications_choice() {
        let mut app = Told {
            keeps: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.close_requested(Asked::Window(TargetId::MAIN));
        session.close_requested(Asked::Application);
        assert!(!session.ending());
        session.step();
        session.stop();
        assert_eq!(
            app.calls,
            [
                "start",
                "close_requested Window(TargetId(0))",
                "close_requested Application",
                "step",
                "stop"
            ]
        );

        let mut app = Told::default();
        let mut session = start(&mut app).expect("it starts");
        session.close_requested(Asked::Window(TargetId::MAIN));
        assert!(session.ending(), "its last window closes");
        // Asked again as it ends, the application is not asked twice.
        session.close_requested(Asked::Application);
        assert!(session.close_windows(|_, _| {}).is_empty());
        session.stop();
        assert_eq!(
            app.calls,
            ["start", "close_requested Window(TargetId(0))", "stop"]
        );
    }

    #[test]
    fn an_application_that_closes_its_window_ends_without_being_asked() {
        let mut app = Told {
            closes_in_step: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.step();
        assert!(session.ending());
        session.close_requested(Asked::Application);
        session.stop();
        assert_eq!(app.calls, ["start", "step", "stop"]);
    }

    /// A window closed while another stays is told, its target whole, then removed; the last ends
    /// the run whole, the termination asked once for every window
    /// (`docs/adr/0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md`).
    #[test]
    fn a_window_closed_while_another_stays_goes_and_the_last_ends_the_run() {
        let mut app = Told {
            opens_second: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        let second = TargetId(1);
        assert_eq!(session.windows.take_opening(), [second]);
        assert_eq!(session.windows.len(), 2);
        session.close_requested(Asked::Window(second));
        assert!(!session.ending(), "the first window stays");
        let mut served = Vec::new();
        let closed = session.close_windows(|_, target| served.push(target));
        assert_eq!(closed, [second]);
        assert_eq!(served, [second]);
        assert!(session.windows.get(second).is_none());
        let (list, _) = session.ui.frame(second);
        assert!(list.is_empty(), "its target went");
        // A close asked of a window gone asks nothing.
        session.close_requested(Asked::Window(second));
        // The whole program: asked once, then every window closes whole.
        session.close_requested(Asked::Application);
        assert!(session.ending());
        assert!(session.close_windows(|_, _| {}).is_empty());
        session.stop();
        assert_eq!(
            app.calls,
            [
                "start",
                "close_requested Window(TargetId(1))",
                "window_closed 1 among 1, its target whole",
                "close_requested Application",
                "stop"
            ]
        );
    }

    /// Where the platform leads back to a program without a window, one that stays open is told
    /// that its last window closed, runs on, and is told that it is opened again, only while it
    /// has no window; elsewhere its last window ends it as any other.
    #[test]
    fn an_application_that_stays_open_outlives_its_last_window_where_the_platform_leads_back() {
        for may_stay in [true, false] {
            let mut app = Told {
                stays: true,
                ..Told::default()
            };
            let mut session = start(&mut app).expect("it starts");
            session.may_stay = may_stay;
            session.close_requested(Asked::Window(TargetId::MAIN));
            assert_eq!(session.ending(), !may_stay);
            let closed = session.close_windows(|_, _| {});
            if !may_stay {
                assert!(closed.is_empty(), "the run ends whole");
                continue;
            }
            assert_eq!(closed, [TargetId::MAIN]);
            session.step();
            assert!(!session.ending(), "it runs without a window");
            session.reopened();
            assert_eq!(session.windows.take_opening(), [TargetId(1)]);
            session.reopened();
            session.close_requested(Asked::Application);
            assert!(session.ending(), "Quit ends it all the same");
            assert_eq!(
                app.calls,
                [
                    "start",
                    "close_requested Window(TargetId(0))",
                    "window_closed 0 among 0, ",
                    "step",
                    "reopened among 0",
                    "close_requested Application",
                ]
            );
        }
    }

    /// Staying open is asked again at each step without a window: an application may stay for as
    /// long as a work of its own lasts.
    #[test]
    fn an_application_without_a_window_ends_at_the_first_step_after_which_it_no_longer_stays() {
        let mut app = Told {
            stays: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.may_stay = true;
        session.close_requested(Asked::Window(TargetId::MAIN));
        assert_eq!(session.close_windows(|_, _| {}), [TargetId::MAIN]);
        session.step();
        assert!(!session.ending(), "it stays open");
        session.app.stays = false;
        session.step();
        assert!(session.ending(), "it stays open no longer");
    }

    #[test]
    fn a_window_that_fails_to_open_closes_and_the_first_failing_alone_ends_the_run() {
        let mut app = Told {
            opens_second: true,
            ..Told::default()
        };
        let mut session = start(&mut app).expect("it starts");
        session.window_failed(TargetId(1));
        assert_eq!(session.close_windows(|_, _| {}), [TargetId(1)]);
        assert!(!session.ending());
        session.window_failed(TargetId::MAIN);
        assert!(session.ending(), "no window stays");
    }

    #[test]
    fn the_requests_of_the_start_wait_for_the_host() {
        let mut app = Told::default();
        let mut session = start(&mut app).expect("it starts");
        let window = session
            .windows
            .get_mut(TargetId::MAIN)
            .expect("the first window");
        assert_eq!(window.title(), "started");
        let requests = window.take_requests();
        assert!(requests.title && !requests.min_size && requests.fullscreen.is_none());
        assert!(!window.take_requests().title);
    }

    #[test]
    fn the_windows_activation_is_asked_once_its_last_request_kept() {
        let mut windows = windows();
        let window = windows.get_mut(TargetId::MAIN).expect("the first window");
        assert_eq!(window.take_requests().activation, None);
        window.request_attention();
        window.bring_to_front();
        assert_eq!(
            window.take_requests().activation,
            Some(uwui_windowing::Activation::Front)
        );
        assert_eq!(window.take_requests().activation, None);
        window.request_attention();
        assert_eq!(
            window.take_requests().activation,
            Some(uwui_windowing::Activation::Attention)
        );
    }

    #[test]
    fn each_window_opened_takes_a_target_never_given_before() {
        let mut windows = windows();
        let second = windows.open(WindowSettings::new("second", "org.example.Test"));
        assert_eq!(second, TargetId(1));
        windows.remove(second);
        let third = windows.open(WindowSettings::new("third", "org.example.Test"));
        assert_eq!(third, TargetId(2));
        assert_eq!(
            windows.take_opening(),
            [third],
            "a window gone is opened no more"
        );
        assert_eq!(
            windows
                .iter()
                .map(crate::Window::target)
                .collect::<Vec<_>>(),
            [TargetId::MAIN, third]
        );
    }

    #[test]
    fn a_resume_reaches_the_applications_next_step() {
        /// Writes down the resumes that its steps read.
        #[derive(Default)]
        struct Reads(Vec<std::time::Duration>);
        impl App for &mut Reads {
            fn start(&mut self, _: &mut Ui, _: &mut Windows) -> Result<(), Box<dyn Error>> {
                Ok(())
            }
            fn step(&mut self, ui: &mut Ui, _: &mut Windows) {
                for action in ui.take_actions() {
                    if let uwui::action::ActionKind::Resumed { suspended } = action.kind {
                        self.0.push(suspended);
                    }
                }
            }
        }
        let mut app = Reads::default();
        let mut session = Session::new(
            look(),
            windows(),
            &mut app,
            Waker::noop().clone(),
            Instant::from_nanos(7),
        )
        .expect("made");
        session.start().expect("it starts");
        session.step();
        session.resumed(std::time::Duration::from_secs(90));
        session.step();
        session.step();
        drop(session);
        assert_eq!(app.0, [std::time::Duration::from_secs(90)]);
    }

    #[test]
    fn the_interface_has_the_hosts_time_before_the_application_starts() {
        let mut app = Told::default();
        let mut session = start(&mut app).expect("it starts");
        let (_, stats) = session.ui.frame(TargetId::MAIN);
        assert_eq!(
            stats.shown,
            uwui::time::FrameShown {
                at: Instant::from_nanos(7),
                source: uwui::time::FrameSource::Started,
            }
        );
    }
}
