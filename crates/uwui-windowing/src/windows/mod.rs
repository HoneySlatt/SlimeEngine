//! uwui's platform layer on Windows, on Win32 through `windows-sys`
//! (`docs/adr/0270-uwuis-desktop-host-on-a-windowing-layer-of-its-own-cut-by-platform-m6d7-cut-in-six.md`,
//! `docs/adr/0317-m6d7c-cut-in-three-windows-on-windows-sys-its-frames-on-the-displays-vertical-blank-direct3d-12-by-default.md`).
//!
//! - *The window*: a top-level window of its own class, aware of each display's scale (per-monitor
//!   awareness, its second version), opened at its logical size times its display's scale; its
//!   title, its smallest size (`WM_GETMINMAXINFO`), filling its display without borders, brought to
//!   the front or flashed for attention; its closing (`WM_CLOSE`) told to the host rather than
//!   done. Its scale follows the display that holds it (`WM_DPICHANGED`), at the size that Windows
//!   suggests, or still filling its display where it fills one. Leaving its display, it comes back
//!   at its place, at the size in logical pixels that it had there, at the scale of the display
//!   that then holds it: Windows' placement keeps a size in physical pixels, which a scale changed
//!   meanwhile would make another. The system groups the windows by their program: the
//!   application's identity is not used.
//! - *Its life* (`life`): a window hidden, minimized, cloaked, its session locked or its display
//!   off, holds its signal until it shows again; Windows' notice of a resume turns the loop at once.
//! - *Covered by others* (`cover`): a thread of the layer's own, whose hooks hear other programs'
//!   window events while the host draws, walks the windows above the window and tells it whether
//!   they cover all of it, which then holds its signal; the window tells it its own changes
//!   (`docs/adr/0322-a-windows-window-covered-by-others-chromiums-rule-borderless-displays-a-net-while-held.md`).
//!   The session's end is never held back: `WM_QUERYENDSESSION` is answered yes, and
//!   `WM_ENDSESSION` gives the host its last call, [`Turn::session_ends`], within the message,
//!   then ends the process, but for an installer's Restart Manager, whose end ends the run
//!   (`docs/adr/0320-m6d7c3-cut-in-three-a-windows-window-held-while-hidden-its-resume-told-at-once-its-sessions-end-never-held-back.md`).
//! - *The loop*: Win32's messages, waited for with `MsgWaitForMultipleObjectsEx`; a wake, the
//!   deadline and the signal each reach the window as a message of the layer's own, so that they
//!   turn Win32's own modal loop too, while the person moves or resizes the window, or opens its
//!   menu. From that loop the layer turns the host itself, through the core's [`Turn`]: frames go
//!   on during a drag. A panic in the window's procedure is held, the modal loop ended, and the
//!   panic resumed once the layer's wait has it back; while it is held, no modal loop turns the
//!   host.
//! - *Its frames' signal*: the vertical blank of the display that holds the window (`signal`).
//!   Windows tells no image's time to this layer yet: the host measures the period from the
//!   signals.
//! - *The pointer*: the mouse's moves, buttons and wheel (`pointer`), each with its message's time,
//!   milliseconds of the system's tick, anchored on the host's clock (`crate::anchor`); its leaving
//!   told through `TrackMouseEvent`; its shapes, the system's cursors. Touch and the pen from their
//!   pointer messages (`touch`), each point at the performance counter's time that Windows gives
//!   it, on the host's clock: each finger a pointer, the pen as the mouse. The layer answers those
//!   messages, so that Windows makes no mouse message of them, and drops a mouse message that it
//!   still marks as made of them; a touchpad's pointer, and the pointer messages of the window's
//!   frame and of its activation, stay Windows'.
//! - *The keyboard*: its messages and their characters, which `TranslateMessage` gives, turned
//!   into keys and modifiers by the translation that every platform tests (`crate::win32_keys`),
//!   from what `keyboard` reads of Win32: the next message, Windows' state of the modifier keys,
//!   the layout's table, built as the window opens and again as the layout changes
//!   (`WM_INPUTLANGCHANGE`). Each key is then handed to Windows' own handling, which keeps Alt+F4,
//!   Alt+Space's system menu, Shift+F10's context menu and the media keys' commands; Alt alone and
//!   F10 open no menu, their `SC_KEYMENU` answered by the layer. The focus, `WM_SETFOCUS` and
//!   `WM_KILLFOCUS`; the keys held forgotten as it goes, and at the end of a modal loop, which takes
//!   the keys meanwhile; at each turn, a Shift or Windows key found up told released.
//! - *The clock*: the performance counter, which counts sleep (`crate::clock`); a resume is told at
//!   the turn that Windows' notice of it starts, or at the first turn after it, measured against
//!   the unbiased interrupt time, else from Windows' notice of the suspend.
//!
//! Every value of the window lives in [`State`], which the window's procedure reaches through the
//! window's own data, and which changes only through cells: the procedure runs within the layer's
//! calls of Win32, and within the host's own (a title set, a swap chain resized), so that no
//! borrow is held across a call that may send a message.

#![expect(unsafe_code, reason = "Win32's calls, through windows-sys")]

mod cover;
mod keyboard;
mod life;
mod pointer;
mod signal;
mod timer;
mod touch;

use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::num::NonZeroIsize;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Waker;
use std::time::Duration;

use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use slime_input::CursorShape;
use uwui_time::{EventTime, Instant};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient,
    ValidateRect,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::POWERBROADCAST_SETTING;
use windows_sys::Win32::System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
use windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    HKL, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Input::Pointer::{GetPointerInfo, GetPointerType, POINTER_INFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, ENDSESSION_CLOSEAPP, EndMenu, FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO,
    FlashWindowEx, GWL_EXSTYLE, GWL_STYLE, GWLP_USERDATA, GetClientRect, GetMessageExtraInfo,
    GetMessageTime, GetWindowLongPtrW, GetWindowPlacement, HCURSOR, HTCLIENT, HWND_TOP, IDC_ARROW,
    IDC_IBEAM, IDC_SIZENS, IDC_SIZEWE, LoadCursorW, MINMAXINFO, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, OBJID_WINDOW, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND,
    PBT_POWERSETTINGCHANGE, PM_REMOVE, PT_POINTER, PeekMessageW, QS_ALLINPUT, RegisterClassExW,
    SET_WINDOW_POS_FLAGS, SIZE_MINIMIZED, SW_SHOWDEFAULT, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetCursor,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, SetWindowTextW,
    ShowWindow, TranslateMessage, UnregisterClassW, WA_INACTIVE, WINDOWPLACEMENT, WINDOWPOS,
    WM_ACTIVATE, WM_APP, WM_CANCELMODE, WM_CAPTURECHANGED, WM_CLOSE, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_ENDSESSION, WM_ENTERMENULOOP, WM_ENTERSIZEMOVE, WM_ERASEBKGND,
    WM_EXITMENULOOP, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_INPUTLANGCHANGE, WM_KILLFOCUS,
    WM_NCCREATE, WM_PAINT, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERENTER,
    WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WM_POWERBROADCAST, WM_QUERYENDSESSION,
    WM_SETCURSOR, WM_SETFOCUS, WM_SIZE, WM_SYSCOMMAND, WM_WINDOWPOSCHANGED, WM_WTSSESSION_CHANGE,
    WM_XBUTTONDOWN, WM_XBUTTONUP, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
    WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

use self::cover::Cover;
use self::life::{Hidden, Hiding, Notices};
use self::pointer::Held;
use self::signal::Signal;
use self::timer::{Deadlines, Poster};
use self::touch::{Point, Pointers};
use crate::anchor::Anchor;
use crate::clock::{self, Suspends};
use crate::running::{self, Turn, Waited};
use crate::wake::{self, Asks};
use crate::win32_keys::{
    Keys, Keystroke, Layout, Stamp, WM_CHAR, WM_DEADCHAR, WM_KEYDOWN, WM_KEYUP, WM_SYSCHAR,
    WM_SYSDEADCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP, keeps_the_menu_closed,
};
use crate::{
    Activation, Configured, Control, Drawn, Error, Happened, Input, Opening, WindowHappened,
    WindowId,
};

/// The layer's own messages: another thread woke the loop, the signal came, the deadline passed,
/// other windows cover the window or no longer do.
const WAKE: u32 = WM_APP;
const SIGNAL: u32 = WM_APP + 1;
const DEADLINE: u32 = WM_APP + 2;
const COVERED: u32 = WM_APP + 3;

/// The mouse left the window, as `TrackMouseEvent` asked: `windows-sys` declares it among the
/// common controls, a feature the layer needs nothing else of.
const WM_MOUSELEAVE: u32 = 0x02A3;

/// How far a deadline may lie for the cover's watch to go on across a wait without a signal asked:
/// frames drawn just in time, again after a frame without an image, or on a timer of the
/// interface's, as a caret's blink, keep their window watched, so that a hold can be confirmed.
const WATCHED_ACROSS: Duration = Duration::from_secs(1);

/// The scale of a window at 96 dots an inch, Windows' scale of 1.
const DPI_OF_ONE: f64 = 96.0;

/// The window class's name, which the process registers once.
const CLASS: &str = "uwui window";

/// `text` as Win32's wide string, ended by a null; a null within it ends it there.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16()
        .take_while(|unit| *unit != 0)
        .chain(std::iter::once(0))
        .collect()
}

/// What remains of the wait for `deadline` at `now`, when its timer came: none once it passed, or
/// with no deadline.
fn still_to_wait(deadline: Option<Instant>, now: Instant) -> Option<Duration> {
    deadline
        .filter(|deadline| now < *deadline)
        .map(|deadline| deadline - now)
}

/// The last error of the calling thread, as the layer's error.
fn failed(what: &str) -> Error {
    Error::new(what, std::io::Error::last_os_error())
}

/// The size in logical pixels, at `scale`, of the client area of a window `outer` physical pixels
/// wide and high, its frame `frame` of them.
fn logical_size(outer: [i32; 2], frame: [i32; 2], scale: f64) -> [f64; 2] {
    [0, 1].map(|side| f64::from((outer[side] - frame[side]).max(0)) / scale)
}

/// `logical` pixels in physical ones, at `scale`, rounded.
fn pixels_at(logical: [f64; 2], scale: f64) -> [u32; 2] {
    logical.map(|side| (side * scale).round() as u32)
}

/// What came since the host's last turn, which the window's procedure gathers.
#[derive(Default)]
struct Told {
    inputs: Vec<(EventTime, Input)>,
    configured: Option<Configured>,
    drawn: Option<Drawn>,
    close: bool,
}

/// What a window's filling its display without borders put aside, to bring it back.
#[derive(Clone, Copy)]
struct Restore {
    style: isize,
    placement: WINDOWPLACEMENT,
    /// The client's size in its place, in logical pixels.
    size: [f64; 2],
}

/// The threads that post the window their messages.
struct Threads {
    signal: Signal,
    deadlines: Deadlines,
    /// None where it did not start, or where `UWUI_COVERED_DRAWS` keeps a covered window drawing.
    cover: Option<Cover>,
}

/// The window and all that its procedure reaches.
struct State {
    window: Cell<HWND>,
    instance: HINSTANCE,
    told: RefCell<Told>,
    /// Whether something came that the host must be told: the wait ends.
    pending: Cell<bool>,
    anchor: RefCell<Anchor>,
    suspends: RefCell<Suspends>,
    asks: OnceCell<Arc<Asks>>,
    threads: OnceCell<Threads>,
    /// The display's dots an inch, 96 at a scale of 1.
    dpi: Cell<u32>,
    /// How the window's images were last told drawn.
    drawn: Cell<Drawn>,
    /// Whether the host was told the window sized, which the first turn tells.
    told_sized: Cell<bool>,
    /// Whether the host closed the window: the layer opens one until M6d.7e1b, and lets it go as
    /// the run ends.
    closed: Cell<bool>,
    /// The reasons that hide the window, which then holds its signal.
    hiding: Cell<Hiding>,
    /// The window's registrations for the system's notices, undone before it goes.
    notices: RefCell<Option<Notices>>,
    /// Whether the session's end was handled, once for the process.
    session_ended: Cell<bool>,
    /// The smallest size asked, in logical pixels.
    min_size: Cell<Option<[u32; 2]>>,
    /// Set while the window fills its display.
    restore: Cell<Option<Restore>>,
    cursor: Cell<HCURSOR>,
    /// Whether the mouse lies in the window, its leaving followed.
    inside: Cell<bool>,
    held: RefCell<Held>,
    /// The fingers and the pen, from their pointer messages.
    pointers: RefCell<Pointers>,
    /// The keyboard: the focus, the modifiers told, the keys held, what waits for its characters.
    keys: RefCell<Keys>,
    /// The table of the layout that the window's thread types with.
    layout: RefCell<Layout>,
    /// The signal asked while the window is hidden, asked again as it shows.
    signal_held: Cell<bool>,
    /// Whether the host waits for the signal that it asked, given or held: it draws.
    awaiting: Cell<bool>,
    /// What the cover's thread was last told: whether the host draws and nothing but a cover hides
    /// the window.
    cover_draws: Cell<bool>,
    /// Whether the person moves or sizes the window, within Win32's modal loop.
    sizing: Cell<bool>,
    images: Cell<u64>,
    /// When the signal last came, not yet told.
    signalled: Cell<Option<Instant>>,
    deadline: Cell<Option<Instant>>,
    /// The host, lent by the layer's wait while it lasts, which a modal loop turns.
    host: Cell<Option<NonNull<dyn Turn>>>,
    /// How deep Win32's modal loops run: a move, a resize, a menu.
    modal: Cell<u32>,
    /// Whether the host's turn runs, which the procedure must not turn again.
    turning: Cell<bool>,
    /// A turn from within a modal loop ended the run.
    ended: Cell<bool>,
    /// A panic in the procedure, resumed once the layer has its thread back.
    panic: RefCell<Option<Box<dyn Any + Send>>>,
    /// Whether the window lives, which the waker reads before it posts.
    alive: Arc<AtomicBool>,
}

impl State {
    /// The state of a window yet to be made, of the program's `instance`, its smallest size asked
    /// `min_size`, its cursor `cursor`.
    fn new(instance: HINSTANCE, min_size: Option<[u32; 2]>, cursor: HCURSOR) -> Self {
        Self {
            window: Cell::new(std::ptr::null_mut()),
            instance,
            told: RefCell::default(),
            pending: Cell::new(false),
            anchor: RefCell::default(),
            suspends: RefCell::new(Suspends::new()),
            asks: OnceCell::new(),
            threads: OnceCell::new(),
            dpi: Cell::new(96),
            drawn: Cell::new(Drawn {
                pixels: [1, 1],
                scale: 1.0,
            }),
            told_sized: Cell::new(false),
            closed: Cell::new(false),
            hiding: Cell::new(Hiding::default()),
            notices: RefCell::new(None),
            session_ended: Cell::new(false),
            min_size: Cell::new(min_size),
            restore: Cell::new(None),
            cursor: Cell::new(cursor),
            inside: Cell::new(false),
            held: RefCell::default(),
            pointers: RefCell::default(),
            keys: RefCell::default(),
            layout: RefCell::default(),
            signal_held: Cell::new(false),
            awaiting: Cell::new(false),
            cover_draws: Cell::new(false),
            sizing: Cell::new(false),
            images: Cell::new(0),
            signalled: Cell::new(None),
            deadline: Cell::new(None),
            host: Cell::new(None),
            modal: Cell::new(0),
            turning: Cell::new(false),
            ended: Cell::new(false),
            panic: RefCell::new(None),
            alive: Arc::new(AtomicBool::new(true)),
        }
    }

    fn hwnd(&self) -> HWND {
        self.window.get()
    }

    fn scale(&self) -> f64 {
        f64::from(self.dpi.get()) / DPI_OF_ONE
    }

    fn threads(&self) -> Option<&Threads> {
        self.threads.get()
    }

    fn cover(&self) -> Option<&Cover> {
        self.threads()?.cover.as_ref()
    }

    /// Tells the cover's thread whether the host draws and nothing but a cover hides the window,
    /// where that changed: its hooks live only while it does.
    fn tell_cover(&self, draws: bool) {
        if self.cover_draws.get() != draws
            && let Some(cover) = self.cover()
        {
            self.cover_draws.set(draws);
            cover.draws(draws);
        }
    }

    /// The host waits for `deadline`, none for none: where it awaits no signal and no deadline
    /// comes within [`WATCHED_ACROSS`], it rests, and the cover's thread unhooks, the window seen.
    fn waits(&self, deadline: Option<Instant>) {
        let soon =
            deadline.is_some_and(|at| at.saturating_duration_since(clock::now()) <= WATCHED_ACROSS);
        if !self.awaiting.get() && !soon {
            self.tell_cover(false);
        }
    }

    /// Tells the cover's thread that something of the window's own can only have uncovered it,
    /// while it watches.
    fn uncovered(&self) {
        if self.cover_draws.get()
            && let Some(cover) = self.cover()
        {
            cover.uncovered();
        }
    }

    /// Resumes a panic that the procedure held.
    fn resume_panic(&self) {
        if let Some(payload) = self.panic.take() {
            resume_unwind(payload);
        }
    }

    /// What came since the last turn.
    fn happened(&self) -> Happened {
        self.resume_panic();
        // Before the events read from here on are timed: their anchor is made again after a
        // suspend.
        let resumed = self.suspends.borrow_mut().resumed();
        if resumed.is_some() {
            self.anchor.borrow_mut().reset();
        }
        // A Shift or Windows key whose release Windows merged with the other Shift's, or a hotkey
        // took.
        let mut found = Vec::new();
        self.keys
            .borrow_mut()
            .turn(keyboard::key_state(), &self.layout.borrow(), &mut found);
        self.tell_keys(found);
        self.pending.set(false);
        let told = std::mem::take(&mut *self.told.borrow_mut());
        let asks = self.asks.get();
        let window = WindowHappened {
            configured: told.configured,
            drawn: told.drawn,
            close_asked: told.close,
            signal: self.signalled.take(),
            presentations: Vec::new(),
            exposed: false,
        };
        let windows = if window.configured.is_some()
            || window.drawn.is_some()
            || window.close_asked
            || window.signal.is_some()
        {
            vec![(WindowId::FIRST, window)]
        } else {
            Vec::new()
        };
        Happened {
            inputs: told
                .inputs
                .into_iter()
                .map(|(time, input)| (time, WindowId::FIRST, input))
                .collect(),
            windows,
            terminated: asks.is_some_and(|asks| asks.take_terminated()),
            woken: asks.is_some_and(|asks| asks.take_woken()),
            resumed,
        }
    }

    /// Tells that `reason` hides the window, or no longer does: the signal asked while it was hidden
    /// is asked again once nothing hides it.
    fn hide(&self, reason: Hidden, hides: bool) {
        let was = self.hiding.get();
        let now = was.with(reason, hides);
        self.hiding.set(now);
        if was.hides()
            && !now.hides()
            && self.signal_held.take()
            && let Some(threads) = self.threads()
        {
            threads.signal.ask();
        }
        if now.hides_but_covered() {
            self.tell_cover(false);
        } else if self.awaiting.get() {
            self.tell_cover(true);
        }
    }

    /// The session ends, as `WM_ENDSESSION` tells, ending it or not, with its `flags`, once for the
    /// process. At an installer's end of the program (Windows' Restart Manager), which leaves the
    /// process to end itself, the run ends, as after a turn that answers [`Control::Exit`]. Else
    /// Windows may end the process as soon as the message returns: the host's last call, then the
    /// process ended at once with the host's status, as Chromium ends it, without the libraries'
    /// handlers of a process's exit, which may wait for threads that Windows already stopped.
    fn session_ends(&self, ending: bool, flags: LPARAM) -> LRESULT {
        if !ending || self.session_ended.replace(true) {
            return 0;
        }
        if flags as u32 & ENDSESSION_CLOSEAPP != 0 {
            self.ended.set(true);
            if self.modal.get() > 0 {
                self.end_modal();
            }
            return 0;
        }
        if let Some(status) = self.end_host() {
            // The application's last lines, which a buffer may still hold.
            let _ = std::io::Write::flush(&mut std::io::stdout());
            // SAFETY: the program's own process, which this call ends at once.
            unsafe { TerminateProcess(GetCurrentProcess(), status as u32) };
        }
        0
    }

    /// The host's last call as the session ends, a reason shown meanwhile on Windows' screen of the
    /// programs that hold the end back: the process's exit status that it answers. None while the
    /// host's own turn runs, while no wait lends it, as before the first, or while the layer holds a
    /// panic, which a clean end would hide: the end is then left to Windows, with a warning, the
    /// run's marker kept.
    fn end_host(&self) -> Option<i32> {
        if self.panic.borrow().is_some() {
            tracing::warn!(
                "the session ends on a panic of the layer: the application is not stopped"
            );
            return None;
        }
        let Some(mut host) = self.host.get().filter(|_| !self.turning.get()) else {
            tracing::warn!(
                "the session ends while the host is not waiting: the application is not stopped"
            );
            return None;
        };
        let reason = wide("Saving its work");
        // SAFETY: the live window, on its own thread, and a reason ended by a null that lives
        // during the call.
        unsafe { ShutdownBlockReasonCreate(self.hwnd(), reason.as_ptr()) };
        let status = {
            self.turning.set(true);
            let _turning = Turning(self);
            // SAFETY: the host is lent by the layer's wait, which this procedure runs within, and
            // which uses it not while it lends it; no turn runs now to hold it.
            unsafe { host.as_mut() }.session_ends()
        };
        // SAFETY: the live window, on its own thread.
        unsafe { ShutdownBlockReasonDestroy(self.hwnd()) };
        Some(status)
    }

    /// Arms the deadline, none to disarm it.
    fn arm(&self, deadline: Option<Instant>) {
        if self.deadline.get() == deadline {
            return;
        }
        self.deadline.set(deadline);
        if let Some(threads) = self.threads() {
            threads
                .deadlines
                .arm(deadline.map(|deadline| deadline - clock::now()));
        }
    }

    fn due(&self) -> bool {
        self.deadline
            .get()
            .is_some_and(|deadline| clock::now() >= deadline)
    }

    /// The window's client area, in physical pixels.
    fn client_pixels(&self) -> [u32; 2] {
        let mut rect = RECT::default();
        // SAFETY: the window is live while the state is, and the rectangle a live one.
        unsafe { GetClientRect(self.hwnd(), &raw mut rect) };
        [rect.right - rect.left, rect.bottom - rect.top]
            .map(|side| u32::try_from(side).unwrap_or(0))
    }

    /// The window's outer size that gives a client area of `pixels`, at its display's scale.
    fn outer(&self, pixels: [u32; 2]) -> [i32; 2] {
        let [width, height] = pixels.map(|side| i32::try_from(side).unwrap_or(i32::MAX));
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        // SAFETY: the window is live; the rectangle a live one, which the call grows.
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd(), GWL_STYLE) as u32;
            let extended = GetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE) as u32;
            AdjustWindowRectExForDpi(&raw mut rect, style, 0, extended, self.dpi.get());
        }
        [rect.right - rect.left, rect.bottom - rect.top]
    }

    /// Logical pixels at the window's scale, in physical ones.
    fn physical(&self, logical: [u32; 2]) -> [u32; 2] {
        pixels_at(logical.map(f64::from), self.scale())
    }

    /// Tells the host the window's size, and how its images are drawn where that changed.
    fn tell_size(&self) {
        if self.hiding.get().has(Hidden::Minimized) {
            return;
        }
        let pixels = self.client_pixels().map(|side| side.max(1));
        let scale = self.scale();
        let size = pixels.map(|side| ((f64::from(side) / scale).round() as u32).max(1));
        let drawn = Drawn { pixels, scale };
        let mut told = self.told.borrow_mut();
        told.configured = Some(Configured {
            size,
            fullscreen: self.restore.get().is_some(),
        });
        if self.drawn.get() != drawn {
            self.drawn.set(drawn);
            told.drawn = Some(drawn);
        }
        self.pending.set(true);
    }

    /// Gives the host `input`, timed by its message.
    fn input(&self, input: Input) {
        // SAFETY: the call reads the calling thread's last message, the one handled.
        let millis = unsafe { GetMessageTime() } as u32;
        let at = self.anchor.borrow_mut().time(millis, clock::now());
        self.tell(EventTime::anchored(at), [input]);
    }

    /// Gives the host `inputs`, each at `at`.
    fn tell(&self, at: EventTime, inputs: impl IntoIterator<Item = Input>) {
        let mut told = self.told.borrow_mut();
        let before = told.inputs.len();
        told.inputs
            .extend(inputs.into_iter().map(|input| (at, input)));
        if told.inputs.len() > before {
            self.pending.set(true);
        }
    }

    /// Gives the host what the keyboard told, each at its message's time, anchored, or as received.
    fn tell_keys(&self, told: Vec<(Stamp, Input)>) {
        let received = clock::now();
        for (stamp, input) in told {
            let at = match stamp {
                Stamp::Message(millis) => {
                    EventTime::anchored(self.anchor.borrow_mut().time(millis, received))
                }
                Stamp::Received => EventTime::received(received),
            };
            self.tell(at, [input]);
        }
    }

    /// Gives the keyboard's message `message` to its translation, with what it reads of Win32:
    /// Windows' state of the keys and the message's time before the next message is read, which
    /// may run a message that another thread sent, so that no borrow is held across it.
    fn keystroke(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        // SAFETY: the call reads the calling thread's last message, the one handled.
        let time = unsafe { GetMessageTime() } as u32;
        let state = keyboard::key_state();
        let next = keyboard::next(self.hwnd());
        let stroke = Keystroke {
            message,
            wparam: wparam as u32,
            lparam: lparam as u32,
            time,
        };
        let mut told = Vec::new();
        self.keys.borrow_mut().message(
            stroke,
            next,
            state,
            &self.layout.borrow(),
            keyboard::scan_of,
            &mut told,
        );
        self.tell_keys(told);
    }

    /// The window took the keyboard's focus, or lost it.
    fn focus(&self, focused: bool) {
        let mut told = Vec::new();
        self.keys.borrow_mut().focus(
            focused,
            keyboard::key_state(),
            &self.layout.borrow(),
            &mut told,
        );
        self.tell_keys(told);
    }

    /// Follows the mouse's leaving the window: told at once where it lies outside already.
    fn track_leaving(&self) {
        let mut track = TRACKMOUSEEVENT {
            cbSize: u32::try_from(size_of::<TRACKMOUSEEVENT>()).unwrap_or(u32::MAX),
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd(),
            dwHoverTime: 0,
        };
        // SAFETY: a live structure whose size its field says, of the live window.
        unsafe { TrackMouseEvent(&raw mut track) };
    }

    /// A point of the pointer that `wparam` names, which the message `message` gives: told where it
    /// is touch's or the pen's, and answered, so that Windows makes no mouse message of it; left to
    /// Windows for another pointer, or one that Windows tells nothing more of.
    fn pointer_point(&self, message: u32, wparam: WPARAM) -> Option<LRESULT> {
        let received = clock::now();
        let id = touch::pointer_id(wparam);
        let mut info = POINTER_INFO::default();
        // SAFETY: a live structure, which the call fills with the pointer's state at the message
        // that the thread handles.
        if unsafe { GetPointerInfo(id, &raw mut info) } == 0 {
            return None;
        }
        let device = touch::device(info.pointerType)?;
        // Where it was at its time, not where Windows predicts a finger to be.
        let mut at = info.ptPixelLocationRaw;
        // SAFETY: the live window, and a live point that the call moves into its client area.
        unsafe { ScreenToClient(self.hwnd(), &raw mut at) };
        let inputs = self.pointers.borrow_mut().point(
            message,
            &Point {
                device,
                id,
                flags: info.pointerFlags,
                at: [at.x as f32, at.y as f32],
            },
        );
        let counted =
            (info.PerformanceCount != 0).then(|| clock::performance_count(info.PerformanceCount));
        self.tell(EventTime::received(received), inputs.received);
        self.tell(touch::stamped(counted, received), inputs.timed);
        Some(0)
    }

    /// The pointer that `wparam` names taken by the window that `lparam` names, as the system's
    /// gestures take one: a finger cancelled, or the pen letting the mouse leave, stamped as
    /// received, the message being sent; nothing where the window keeps it. Left to Windows for a
    /// pointer that is neither followed nor touch's nor the pen's.
    fn pointer_lost(&self, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let id = touch::pointer_id(wparam);
        let lost = if lparam as HWND == self.hwnd() {
            None
        } else {
            self.pointers.borrow_mut().lost(id)
        };
        if let Some(input) = lost {
            self.tell(EventTime::received(clock::now()), [input]);
            return Some(0);
        }
        let mut kind = PT_POINTER;
        // SAFETY: a live value, which the call writes.
        let read = unsafe { GetPointerType(id, &raw mut kind) } != 0;
        (read && touch::device(kind).is_some()).then_some(0)
    }

    /// Handles `message`; none to leave it to Windows' own handling.
    fn message(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        if let Some(input) = pointer::translate(message, wparam, lparam) {
            // The side buttons' messages ask for TRUE, the others for zero.
            let answer = LRESULT::from(matches!(message, WM_XBUTTONDOWN | WM_XBUTTONUP));
            // Made by Windows of touch or the pen, whose own messages the layer reads: dropped.
            // SAFETY: the call reads the calling thread's last message, the one handled.
            if pointer::made_of_touch_or_pen(unsafe { GetMessageExtraInfo() }) {
                return Some(answer);
            }
            if matches!(input, Input::PointerMoved { .. }) {
                if !self.inside.replace(true) {
                    self.track_leaving();
                }
                // The pointer on the window, not held by it: some of it is seen.
                if self.hiding.get().has(Hidden::Covered) && !self.held.borrow().any() {
                    self.uncovered();
                }
            }
            let capture = self.held.borrow_mut().follow(&input);
            self.input(input);
            match capture {
                // SAFETY: the live window, on its own thread.
                Some(true) => unsafe {
                    SetCapture(self.hwnd());
                },
                Some(false) => {
                    // SAFETY: a call of the window's own thread.
                    unsafe { ReleaseCapture() };
                    // A drag released outside the window is told to have left it.
                    self.track_leaving();
                }
                None => {}
            }
            return Some(answer);
        }
        match message {
            WM_MOUSELEAVE => {
                self.inside.set(false);
                // Nor while the pen, which moves the same pointer, lies near the window.
                if !self.held.borrow().any() && !self.pointers.borrow().pen_near() {
                    self.input(Input::PointerLeft {
                        pointer: slime_input::Pointer::MOUSE,
                    });
                }
                Some(0)
            }
            WM_CAPTURECHANGED => {
                // Another window took the capture, as a dialog of the system: what was held is
                // let go of.
                if lparam as HWND != self.hwnd() {
                    let released = self.held.borrow_mut().release_all();
                    // Sent, not posted: no message's time is its own; stamped as received.
                    self.tell(EventTime::received(clock::now()), released);
                }
                Some(0)
            }
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERENTER
            | WM_POINTERLEAVE => self.pointer_point(message, wparam),
            WM_POINTERCAPTURECHANGED => self.pointer_lost(wparam, lparam),
            WM_SETCURSOR => {
                if u32::from((lparam & 0xFFFF) as u16) == HTCLIENT {
                    // SAFETY: a cursor that the system loaded, which lives as the process does.
                    unsafe { SetCursor(self.cursor.get()) };
                    return Some(1);
                }
                None
            }
            WM_CLOSE => {
                self.told.borrow_mut().close = true;
                self.pending.set(true);
                Some(0)
            }
            WM_SIZE => {
                let minimized = wparam == SIZE_MINIMIZED as usize;
                self.hide(Hidden::Minimized, minimized);
                if !minimized {
                    self.tell_size();
                }
                Some(0)
            }
            WM_DPICHANGED => {
                self.dpi.set(u32::from((wparam >> 16) as u16));
                if self.restore.get().is_some() {
                    // Filling its display, the window keeps filling it, whatever Windows suggests:
                    // neither raised nor activated by Windows' notice, nor moved while minimized.
                    if !self.hiding.get().has(Hidden::Minimized) {
                        self.fill_monitor(SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                    self.tell_size();
                    return Some(0);
                }
                // SAFETY: Windows gives the rectangle that it suggests, live during the message.
                let suggested = unsafe { *(lparam as *const RECT) };
                // SAFETY: the live window, which the call moves and sizes, sending its messages.
                unsafe {
                    SetWindowPos(
                        self.hwnd(),
                        std::ptr::null_mut(),
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                // Told even where the size in pixels stays the same.
                self.tell_size();
                Some(0)
            }
            WM_GETMINMAXINFO => {
                if let Some(min) = self.min_size.get() {
                    let [width, height] = self.outer(self.physical(min));
                    // SAFETY: Windows gives the structure to fill, live during the message.
                    let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
                    info.ptMinTrackSize = POINT {
                        x: width,
                        y: height,
                    };
                }
                Some(0)
            }
            WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => {
                self.modal.set(self.modal.get() + 1);
                if message == WM_ENTERSIZEMOVE {
                    // Seen while the person moves it: nothing is walked until it ends.
                    self.sizing.set(true);
                    if let Some(cover) = self.cover() {
                        cover.own_moving(true);
                    }
                }
                None
            }
            WM_EXITSIZEMOVE | WM_EXITMENULOOP => {
                self.modal.set(self.modal.get().saturating_sub(1));
                if message == WM_EXITSIZEMOVE {
                    self.sizing.set(false);
                    if let Some(cover) = self.cover() {
                        cover.own_moving(false);
                    }
                }
                // The loop took the keys meanwhile, their releases among them.
                let mut told = Vec::new();
                self.keys.borrow_mut().modal_ended(
                    keyboard::key_state(),
                    &self.layout.borrow(),
                    &mut told,
                );
                self.tell_keys(told);
                None
            }
            // Each key is handed to Windows' own handling too: Alt+F4, Alt+Space, Shift+F10's
            // context menu, the media keys' commands, Alt+Tab's switch.
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR | WM_DEADCHAR
            | WM_SYSCHAR | WM_SYSDEADCHAR => {
                self.keystroke(message, wparam, lparam);
                None
            }
            // Alt alone and F10 reach the program and open no menu, Alt with a letter does not
            // beep; Alt+Space opens the system's menu still.
            WM_SYSCOMMAND if keeps_the_menu_closed(wparam as u32, lparam as u32) => Some(0),
            WM_SETFOCUS => {
                self.focus(true);
                None
            }
            WM_KILLFOCUS => {
                self.focus(false);
                None
            }
            WM_INPUTLANGCHANGE => {
                // Its parameter is the new layout.
                *self.layout.borrow_mut() = keyboard::table(lparam as HKL);
                self.keys.borrow_mut().layout_changed();
                None
            }
            // The swap chain draws all of the window: nothing to erase or paint.
            WM_ERASEBKGND => Some(1),
            WM_PAINT => {
                // SAFETY: the live window, all of which is drawn.
                unsafe { ValidateRect(self.hwnd(), std::ptr::null()) };
                Some(0)
            }
            WAKE => {
                self.pending.set(true);
                Some(0)
            }
            COVERED => {
                self.hide(Hidden::Covered, wparam != 0);
                Some(0)
            }
            // Raised by the person or by a program: it lies above what covered it. Moved or sized,
            // or brought before others: what covered it may not now.
            WM_ACTIVATE => {
                if u32::from((wparam & 0xFFFF) as u16) != WA_INACTIVE {
                    self.uncovered();
                }
                None
            }
            WM_WINDOWPOSCHANGED => {
                // SAFETY: Windows gives the window's new place, live during the message.
                let placed = unsafe { &*(lparam as *const WINDOWPOS) };
                let unchanged = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
                if !self.sizing.get() && placed.flags & unchanged != unchanged {
                    self.uncovered();
                }
                // Windows' own handling sends `WM_SIZE` and `WM_MOVE`.
                None
            }
            SIGNAL => {
                self.awaiting.set(false);
                if let Some(threads) = self.threads() {
                    self.signalled.set(Some(threads.signal.last()));
                    self.pending.set(true);
                }
                Some(0)
            }
            DEADLINE => {
                // The timer counts on the system's interrupt time, the deadline on the host's
                // clock: one that signals a little early is armed again for what remains, which
                // the wait, or the modal loop's turn, reads.
                if let Some(remains) = still_to_wait(self.deadline.get(), clock::now())
                    && let Some(threads) = self.threads()
                {
                    threads.deadlines.arm(Some(remains));
                }
                Some(0)
            }
            WM_POWERBROADCAST => {
                match wparam as u32 {
                    PBT_APMSUSPEND => self.suspends.borrow_mut().suspending(),
                    PBT_APMRESUMEAUTOMATIC => {
                        self.suspends.borrow_mut().notified();
                        self.pending.set(true);
                        self.uncovered();
                    }
                    PBT_POWERSETTINGCHANGE if lparam != 0 => {
                        // SAFETY: Windows gives the setting that changed, live during the message.
                        let setting = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
                        if let Some(shown) = life::display_shown(setting) {
                            self.hide(Hidden::DisplayOff, !shown);
                        }
                    }
                    _ => {}
                }
                Some(1)
            }
            WM_WTSSESSION_CHANGE => {
                match wparam as u32 {
                    WTS_SESSION_LOCK => self.hide(Hidden::Locked, true),
                    WTS_SESSION_UNLOCK => self.hide(Hidden::Locked, false),
                    _ => {}
                }
                Some(0)
            }
            // Never held back: the application's `stop` comes at the end itself.
            WM_QUERYENDSESSION => Some(1),
            WM_ENDSESSION => Some(self.session_ends(wparam != 0, lparam)),
            WM_DISPLAYCHANGE => {
                // A display's mode or the displays changed: the signal reads its period again, and
                // what covers the window is walked again.
                if let Some(threads) = self.threads() {
                    threads.signal.displays_changed();
                }
                self.uncovered();
                None
            }
            _ => None,
        }
    }

    /// Turns the host from within Win32's modal loop, where something came or the deadline passed;
    /// never while a panic is held, which the layer's wait resumes. Resumed here, it would unwind
    /// to the procedure, which would hold it and end the modal loop again, by a message that would
    /// come back here, and so on until the stack ran out.
    fn turn_within(&self) {
        if self.modal.get() == 0
            || self.turning.get()
            || self.ended.get()
            || self.panic.borrow().is_some()
        {
            return;
        }
        let Some(mut host) = self.host.get() else {
            return;
        };
        if !self.pending.get() && !self.due() {
            return;
        }
        let happened = self.happened();
        let control = {
            self.turning.set(true);
            let _turning = Turning(self);
            let mut view = View(self);
            // SAFETY: the host is lent by the layer's wait, which this procedure runs within, and
            // which uses it not while it lends it; no turn runs now to hold it.
            unsafe { host.as_mut() }.turn(&mut view, happened)
        };
        match control {
            Control::Wait(deadline) => {
                self.arm(deadline);
                self.waits(deadline);
            }
            Control::Exit => {
                self.ended.set(true);
                self.end_modal();
            }
        }
    }

    /// Ends Win32's modal loop, a move, a resize or a menu.
    fn end_modal(&self) {
        // SAFETY: calls of the window's own thread, on the live window.
        unsafe {
            EndMenu();
            SendMessageW(self.hwnd(), WM_CANCELMODE, 0, 0);
        }
    }

    /// Puts the window over the whole of the display that holds most of it, raised and activated
    /// unless `flags` say otherwise; nothing where Windows tells no display.
    fn fill_monitor(&self, flags: SET_WINDOW_POS_FLAGS) {
        let hwnd = self.hwnd();
        let mut monitor = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(u32::MAX),
            ..Default::default()
        };
        // SAFETY: the live window, and a live structure whose size its field says.
        let read = unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
        };
        if read == 0 {
            return;
        }
        let area = monitor.rcMonitor;
        // SAFETY: the live window, which the call moves and sizes, sending its messages.
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOP,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                SWP_FRAMECHANGED | SWP_NOOWNERZORDER | flags,
            );
        }
    }

    /// Fills or leaves the window's display.
    fn set_fullscreen(&self, fullscreen: bool) {
        let hwnd = self.hwnd();
        match (fullscreen, self.restore.get()) {
            (true, None) => {
                let mut placement = WINDOWPLACEMENT {
                    length: u32::try_from(size_of::<WINDOWPLACEMENT>()).unwrap_or(u32::MAX),
                    ..Default::default()
                };
                // SAFETY: the live window, and a live structure whose size its field says.
                let style = unsafe {
                    GetWindowPlacement(hwnd, &raw mut placement);
                    GetWindowLongPtrW(hwnd, GWL_STYLE)
                };
                // Its place's own size, maximized or not, at its scale; its frame, of its style.
                let place = placement.rcNormalPosition;
                let size = logical_size(
                    [place.right - place.left, place.bottom - place.top],
                    self.outer([0, 0]),
                    self.scale(),
                );
                // Set before the window moves, whose size it then tells filling.
                self.restore.set(Some(Restore {
                    style,
                    placement,
                    size,
                }));
                // SAFETY: the live window, whose style the call changes.
                unsafe {
                    SetWindowLongPtrW(
                        hwnd,
                        GWL_STYLE,
                        (style & !(WS_OVERLAPPEDWINDOW as isize)) | WS_POPUP as isize,
                    );
                }
                self.fill_monitor(0);
            }
            (false, Some(restore)) => {
                self.restore.set(None);
                // SAFETY: the live window, given back its style and place; shown or not as it is
                // now, a window that filled its display as it opened having been put aside hidden.
                unsafe {
                    let visible = GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_VISIBLE as isize;
                    SetWindowLongPtrW(
                        hwnd,
                        GWL_STYLE,
                        (restore.style & !(WS_VISIBLE as isize)) | visible,
                    );
                    SetWindowPlacement(hwnd, &raw const restore.placement);
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOZORDER
                            | SWP_NOOWNERZORDER
                            | SWP_FRAMECHANGED,
                    );
                }
                self.back_at(restore.size);
            }
            _ => return,
        }
        // Told even where the size stays the same.
        self.tell_size();
    }

    /// Gives the window back in its place, maximized or not, the size of `logical` pixels at the
    /// scale of the display that holds it now, as `WM_DPICHANGED` told it, a change that its
    /// placement's return may have sent: Windows' placement keeps a size in physical pixels.
    fn back_at(&self, logical: [f64; 2]) {
        let hwnd = self.hwnd();
        let mut placement = WINDOWPLACEMENT {
            length: u32::try_from(size_of::<WINDOWPLACEMENT>()).unwrap_or(u32::MAX),
            ..Default::default()
        };
        // SAFETY: the live window, and a live structure whose size its field says.
        if unsafe { GetWindowPlacement(hwnd, &raw mut placement) } == 0 {
            return;
        }
        let [width, height] = self.outer(pixels_at(logical, self.scale()));
        let place = &mut placement.rcNormalPosition;
        if place.right - place.left == width && place.bottom - place.top == height {
            return;
        }
        place.right = place.left + width;
        place.bottom = place.top + height;
        // SAFETY: the live window, given its own placement but for its size in its place.
        unsafe { SetWindowPlacement(hwnd, &raw const placement) };
    }
}

thread_local! {
    /// The window whose cloak the hook follows on this thread, and its state: set while its
    /// registrations live, which `Platform`'s drop undoes before the state goes.
    static CLOAK_FOLLOWED: Cell<Option<(HWND, NonNull<State>)>> = const { Cell::new(None) };
}

/// The hook of the cloak's events of the program's own windows, which Windows calls on the window's thread
/// within its calls that read messages, a window's own procedure's included: the followed window's
/// cloak read again, and its signal held or asked again. A panic is held as the procedure holds
/// one.
unsafe extern "system" fn cloak_changed(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != OBJID_WINDOW || child != CHILDID_SELF as i32 {
        return;
    }
    let Some((followed, state)) = CLOAK_FOLLOWED.get() else {
        return;
    };
    if followed != hwnd {
        return;
    }
    // SAFETY: the state lives while it is followed, and changes only through its cells.
    let state = unsafe { state.as_ref() };
    if let Err(payload) = catch_unwind(AssertUnwindSafe(|| {
        state.hide(Hidden::Cloaked, life::cloaked(hwnd));
    })) && state.panic.replace(Some(payload)).is_none()
    {
        state.end_modal();
    }
}

/// The window's procedure: each message handled by the window's state, a panic held for the
/// layer to resume, the host turned from within a modal loop.
unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: Windows gives the window's creation, whose parameter is the state that `open`
        // made and keeps live until the window goes.
        unsafe {
            let creation = &*(lparam as *const CREATESTRUCTW);
            let state = creation.lpCreateParams.cast::<State>();
            (*state).window.set(hwnd);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
        }
    }
    // SAFETY: the window's data is null, or the state that `open` set, live until the window goes.
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State };
    // SAFETY: as above.
    let Some(state) = (unsafe { state.as_ref() }) else {
        // SAFETY: Windows' own handling of a message of the live window.
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };
    let handled = catch_unwind(AssertUnwindSafe(|| {
        let answer = state.message(message, wparam, lparam);
        state.turn_within();
        answer
    }));
    match handled {
        Ok(Some(answer)) => answer,
        // SAFETY: Windows' own handling of a message of the live window.
        Ok(None) => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        Err(payload) => {
            if state.panic.replace(Some(payload)).is_none() {
                state.end_modal();
            }
            0
        }
    }
}

/// The window's requests and reads, on its state: the platform's own, and the view that a turn
/// from within a modal loop is given.
struct View<'a>(&'a State);

impl running::Platform for View<'_> {
    fn happened(&mut self) -> Result<Happened, Error> {
        Ok(self.0.happened())
    }

    /// Never called: the layer's own wait serves the loop, which a turn from within it never
    /// reaches.
    fn wait(&mut self, _: Option<Instant>, _: &mut dyn Turn) -> Result<Waited, Error> {
        Ok(Waited::Ready)
    }

    /// The window, once, at the first turn.
    fn sized(&mut self) -> Vec<(WindowId, Drawn)> {
        let state = self.0;
        if state.told_sized.replace(true) {
            return Vec::new();
        }
        vec![(WindowId::FIRST, state.drawn.get())]
    }

    /// The layer opens one window until M6d.7e1b.
    fn open(&mut self, _: Opening) -> Result<WindowId, Error> {
        Err(Error(
            "uwui's host opens one window on Windows until M6d.7e1b".to_owned(),
        ))
    }

    fn has(&self, window: WindowId) -> bool {
        window == WindowId::FIRST && !self.0.closed.get()
    }

    /// The one window is let go of as the run ends: here it is closed to the host.
    fn destroy(&mut self, window: WindowId) {
        if window == WindowId::FIRST {
            self.0.closed.set(true);
        }
    }

    fn raw_handles(&self, window: WindowId) -> Option<(RawDisplayHandle, RawWindowHandle)> {
        if !self.has(window) {
            return None;
        }
        let state = self.0;
        let mut window = Win32WindowHandle::new(
            NonZeroIsize::new(state.hwnd() as isize)
                .expect("the window is made before its state is reached"),
        );
        window.hinstance = NonZeroIsize::new(state.instance as isize);
        Some((
            RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
            RawWindowHandle::Win32(window),
        ))
    }

    fn now(&self) -> Instant {
        clock::now()
    }

    fn waker(&self) -> Waker {
        self.0
            .asks
            .get()
            .map_or_else(|| Waker::noop().clone(), Asks::waker)
    }

    fn set_title(&mut self, _: WindowId, title: &str) {
        let title = wide(title);
        // SAFETY: the live window, and a wide string ended by a null, read during the call.
        unsafe { SetWindowTextW(self.0.hwnd(), title.as_ptr()) };
    }

    fn set_min_size(&mut self, _: WindowId, size: Option<[u32; 2]>) -> bool {
        let state = self.0;
        state.min_size.set(size);
        if let Some(min) = size {
            let [width, height] = state.client_pixels();
            let [least_width, least_height] = state.physical(min);
            if width < least_width || height < least_height {
                let [outer_width, outer_height] =
                    state.outer([width.max(least_width), height.max(least_height)]);
                // SAFETY: the live window, which the call sizes, sending its messages.
                unsafe {
                    SetWindowPos(
                        state.hwnd(),
                        std::ptr::null_mut(),
                        0,
                        0,
                        outer_width,
                        outer_height,
                        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }
        false
    }

    fn set_fullscreen(&mut self, _: WindowId, fullscreen: bool) {
        self.0.set_fullscreen(fullscreen);
    }

    fn activate(&mut self, _: WindowId, activation: Activation) {
        let hwnd = self.0.hwnd();
        // Windows may refuse the front to a program that the person did not last use: it asks
        // for attention then.
        // SAFETY: the live window.
        if activation == Activation::Front && unsafe { SetForegroundWindow(hwnd) } != 0 {
            return;
        }
        let flash = FLASHWINFO {
            cbSize: u32::try_from(size_of::<FLASHWINFO>()).unwrap_or(u32::MAX),
            hwnd,
            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
            uCount: 0,
            dwTimeout: 0,
        };
        // SAFETY: a live structure whose size its field says, of the live window.
        unsafe { FlashWindowEx(&raw const flash) };
    }

    fn set_cursor(&mut self, _: WindowId, shape: CursorShape) {
        let name = match shape {
            CursorShape::Text => IDC_IBEAM,
            CursorShape::ResizeHorizontal => IDC_SIZEWE,
            CursorShape::ResizeVertical => IDC_SIZENS,
            _ => IDC_ARROW,
        };
        // SAFETY: one of the system's cursors, which the call loads once and shares.
        let cursor = unsafe { LoadCursorW(std::ptr::null_mut(), name) };
        if cursor.is_null() {
            return;
        }
        self.0.cursor.set(cursor);
        if self.0.inside.get() {
            // SAFETY: a cursor of the system's, which lives as the process does.
            unsafe { SetCursor(cursor) };
        }
    }

    fn ask_signal(&mut self, _: WindowId) -> u64 {
        let state = self.0;
        let image = state.images.get();
        state.images.set(image + 1);
        // This ask takes the place of one held, which the verdict healed below would ask again.
        state.signal_held.set(false);
        // The cover's verdict, read again: a message of it that a full queue lost is healed here.
        if let Some(cover) = state.cover() {
            let covered = cover.covered();
            if covered != state.hiding.get().has(Hidden::Covered) {
                state.hide(Hidden::Covered, covered);
            }
        }
        state.awaiting.set(true);
        if state.hiding.get().hides() {
            state.signal_held.set(true);
        } else if let Some(threads) = state.threads() {
            threads.signal.ask();
        }
        state.tell_cover(!state.hiding.get().hides_but_covered());
        image
    }
}

/// The platform: the window's state, where its procedure finds it.
pub(crate) struct Platform {
    /// Made by `Box::into_raw` and freed by `Drop` once the window went: the window's data holds
    /// the same pointer, which no box then claims as its own alone.
    state: NonNull<State>,
}

impl Platform {
    fn state(&self) -> &State {
        // SAFETY: the state lives until `Drop` frees it, and changes only through its cells.
        unsafe { self.state.as_ref() }
    }

    /// Opens the window as `opening` says.
    pub(crate) fn open(opening: Opening) -> Result<Self, Error> {
        // Each display's scale, its second version; a manifest or the host may have set it first,
        // which the call then refuses, harmlessly.
        // SAFETY: a constant context that Windows defines.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        // SAFETY: null names the program's own module, which lives as the process does.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class = wide(CLASS);
        let description = WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(u32::MAX),
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        // SAFETY: a live description whose class name lives during the call. A class registered
        // already by an earlier run in the process answers zero, and serves.
        unsafe { RegisterClassExW(&raw const description) };
        // SAFETY: the system's arrow, loaded once and shared.
        let arrow = unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) };
        let state = Box::into_raw(Box::new(State::new(instance, opening.min_size, arrow)));
        // SAFETY: the box just made, never null.
        let state = unsafe { NonNull::new_unchecked(state) };
        let title = wide(&opening.title);
        // SAFETY: the class registered above, a title ended by a null, and the state, which the
        // procedure reaches from `WM_NCCREATE` on, and which outlives the window.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                state.as_ptr().cast_const().cast(),
            )
        };
        if hwnd.is_null() {
            let error = failed("the window could not open");
            // SAFETY: the box made above, which no window holds: none was made.
            let state = unsafe { Box::from_raw(state.as_ptr()) };
            state.resume_panic();
            return Err(error);
        }
        // Owned first, so that a panic held during the creation destroys the window as it unwinds.
        let platform = Self { state };
        let state = platform.state();
        state.resume_panic();
        // SAFETY: the live window.
        state.dpi.set(unsafe { GetDpiForWindow(hwnd) }.max(1));
        let [width, height] = state.outer(state.physical(opening.size));
        // SAFETY: the live window, which the call sizes, sending its messages.
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        let window = Poster(hwnd as isize);
        let alive = Arc::clone(&state.alive);
        // The waker outlives the window, in the interface's tasks and in the termination's
        // handler: it posts nothing once the window goes.
        let asks = Asks::new(move || {
            if alive.load(Ordering::Acquire) {
                window.post(WAKE, 0);
            }
        });
        wake::on_termination(&asks);
        let _ = state.asks.set(asks);
        let threads = Threads {
            signal: Signal::start(window, SIGNAL)
                .map_err(|cause| Error::new("the signal's thread", cause))?,
            deadlines: Deadlines::start(window, DEADLINE)
                .map_err(|cause| Error::new("the deadlines' thread", cause))?,
            cover: Cover::start(window, COVERED).unwrap_or_else(|error| {
                tracing::warn!(%error, "the cover's thread: a covered window keeps drawing");
                None
            }),
        };
        let _ = state.threads.set(threads);
        // Before the window shows, which gives it the focus and the keys.
        *state.layout.borrow_mut() = keyboard::table(keyboard::current());
        if opening.fullscreen {
            state.set_fullscreen(true);
        }
        // Before the window shows: Windows tells its display's state at once.
        // A window opens shown, never cloaked: a cloak read here whose end the hook missed would
        // hold the frames for good.
        *state.notices.borrow_mut() = Some(Notices::register(hwnd, Some(cloak_changed)));
        CLOAK_FOLLOWED.set(Some((hwnd, platform.state)));
        // SAFETY: the live window, shown as the program's start asks.
        unsafe { ShowWindow(hwnd, SW_SHOWDEFAULT) };
        state.resume_panic();
        state.tell_size();
        Ok(platform)
    }
}

impl running::Platform for Platform {
    fn happened(&mut self) -> Result<Happened, Error> {
        View(self.state()).happened()
    }

    fn wait(&mut self, deadline: Option<Instant>, host: &mut dyn Turn) -> Result<Waited, Error> {
        let state = self.state();
        state.arm(deadline);
        // SAFETY: the lifetime of the host is erased while it is lent; the guard takes it back
        // before this wait returns, a panic's unwinding included, and the procedure reaches it
        // only within the wait.
        let lent: NonNull<dyn Turn> = unsafe {
            std::mem::transmute::<NonNull<dyn Turn + '_>, NonNull<dyn Turn>>(NonNull::from(host))
        };
        state.host.set(Some(lent));
        let _lent = Lent(state);
        let mut message = MSG::default();
        loop {
            // SAFETY: a live message, which the calls fill, then read, of this thread's queue.
            while unsafe { PeekMessageW(&raw mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) }
                != 0
            {
                // SAFETY: the message just taken.
                unsafe {
                    TranslateMessage(&raw const message);
                    DispatchMessageW(&raw const message);
                }
                state.resume_panic();
                if state.ended.get() {
                    return Ok(Waited::Ended);
                }
            }
            // A sent message, which `PeekMessageW` hands the procedure itself, may have ended the
            // run or panicked too.
            state.resume_panic();
            if state.ended.get() {
                return Ok(Waited::Ended);
            }
            if state.pending.get() || state.due() {
                return Ok(Waited::Ready);
            }
            state.waits(deadline);
            // SAFETY: no handle: the wait ends with a message in the queue, seen or not.
            unsafe {
                MsgWaitForMultipleObjectsEx(
                    0,
                    std::ptr::null(),
                    windows_sys::Win32::System::Threading::INFINITE,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
            }
        }
    }

    fn sized(&mut self) -> Vec<(WindowId, Drawn)> {
        View(self.state()).sized()
    }

    fn open(&mut self, opening: Opening) -> Result<WindowId, Error> {
        View(self.state()).open(opening)
    }

    fn has(&self, window: WindowId) -> bool {
        View(self.state()).has(window)
    }

    fn destroy(&mut self, window: WindowId) {
        View(self.state()).destroy(window);
    }

    fn raw_handles(&self, window: WindowId) -> Option<(RawDisplayHandle, RawWindowHandle)> {
        View(self.state()).raw_handles(window)
    }

    fn now(&self) -> Instant {
        clock::now()
    }

    fn waker(&self) -> Waker {
        View(self.state()).waker()
    }

    fn set_title(&mut self, window: WindowId, title: &str) {
        View(self.state()).set_title(window, title);
    }

    fn set_min_size(&mut self, window: WindowId, size: Option<[u32; 2]>) -> bool {
        View(self.state()).set_min_size(window, size)
    }

    fn set_fullscreen(&mut self, window: WindowId, fullscreen: bool) {
        View(self.state()).set_fullscreen(window, fullscreen);
    }

    fn activate(&mut self, window: WindowId, activation: Activation) {
        View(self.state()).activate(window, activation);
    }

    fn set_cursor(&mut self, window: WindowId, shape: CursorShape) {
        View(self.state()).set_cursor(window, shape);
    }

    fn ask_signal(&mut self, window: WindowId) -> u64 {
        View(self.state()).ask_signal(window)
    }
}

/// The host lent to the window's procedure, taken back as the wait ends.
struct Lent<'a>(&'a State);

impl Drop for Lent<'_> {
    fn drop(&mut self) {
        self.0.host.set(None);
    }
}

/// The host's turn from within a modal loop, marked while it runs, unmarked as it ends, a panic's
/// unwinding included, which leaves the host held by no turn.
struct Turning<'a>(&'a State);

impl Drop for Turning<'_> {
    fn drop(&mut self) {
        self.0.turning.set(false);
    }
}

impl Drop for Platform {
    fn drop(&mut self) {
        // The threads end first, and the waker posts no more: nothing posts to a window that went.
        // SAFETY: no other reference to the state lives: no message is dispatched while the
        // threads are joined, and the procedure and the cloak's hook reach the state only within
        // the calls that read messages.
        drop(unsafe { self.state.as_mut() }.threads.take());
        let state = self.state();
        state.alive.store(false, Ordering::Release);
        // Undone while the window lives, its hook first: nothing then reaches the state.
        drop(state.notices.take());
        CLOAK_FOLLOWED.set(None);
        let hwnd = state.hwnd();
        let class = wide(CLASS);
        // SAFETY: the live window, which the call destroys, its procedure reaching the state,
        // live until it is freed below; then the class, registered by `open`.
        unsafe {
            DestroyWindow(hwnd);
            UnregisterClassW(class.as_ptr(), state.instance);
        }
        // SAFETY: the box that `open` made; the window that held it went, and nothing else does.
        let state = unsafe { Box::from_raw(self.state.as_ptr()) };
        // A panic in the procedure during the window's end is dropped: the layer is closing.
        drop(state.panic.take());
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;

    #[test]
    fn a_timer_that_comes_before_its_deadline_is_armed_again_for_what_remains() {
        let at = |micros: u64| Instant::from_nanos(micros * 1_000);
        // Early by 300 µs, as a timer on the interrupt time may come.
        assert_eq!(
            still_to_wait(Some(at(10_000)), at(9_700)),
            Some(Duration::from_micros(300))
        );
        // On time, or late, or with no deadline: nothing to wait for.
        assert_eq!(still_to_wait(Some(at(10_000)), at(10_000)), None);
        assert_eq!(still_to_wait(Some(at(10_000)), at(12_000)), None);
        assert_eq!(still_to_wait(None, at(12_000)), None);
    }

    #[test]
    fn a_window_leaving_its_display_comes_back_at_its_logical_size_at_the_scale_then() {
        // 800 by 600 at a scale of 1, a frame of 16 by 39 around it.
        let size = logical_size([816, 639], [16, 39], 1.0);
        assert_eq!(size, [800.0, 600.0]);
        // Its display's scale changed while it filled it, or it comes back on another display.
        assert_eq!(pixels_at(size, 1.5), [1200, 900]);
        assert_eq!(pixels_at(size, 1.25), [1000, 750]);
        // At the scale that it left: the same pixels, odd ones included, never one more or less.
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.5] {
            for client in [[801, 601], [1003, 517], [333, 1]] {
                let frame = [14, 31];
                let outer = [client[0] + frame[0], client[1] + frame[1]];
                let size = logical_size(outer, frame, scale);
                assert_eq!(
                    pixels_at(size, scale),
                    client.map(|side| side as u32),
                    "{client:?} at {scale}"
                );
            }
        }
        // 801 pixels at 1.5 are 534 logical ones: 534 at 1.
        assert_eq!(
            pixels_at(logical_size([801 + 14, 601 + 31], [14, 31], 1.5), 1.0),
            [534, 401]
        );
        // A frame larger than the window, as Windows never gives: no size below nothing.
        assert_eq!(logical_size([10, 10], [16, 39], 1.0), [0.0, 0.0]);
    }

    #[test]
    fn the_mouse_is_not_told_left_while_the_pen_that_moves_it_is_near() {
        let state = State::new(std::ptr::null_mut(), None, std::ptr::null_mut());
        let leaves = || {
            let told = state.told.borrow();
            told.inputs
                .iter()
                .filter(|(_, input)| matches!(input, Input::PointerLeft { .. }))
                .count()
        };
        let pen = |message| {
            state.pointers.borrow_mut().point(
                message,
                &Point {
                    device: touch::Device::Pen,
                    id: 3,
                    flags: 0,
                    at: [1.0, 2.0],
                },
            )
        };
        // The pen comes near, moving the system's cursor: the mouse's leaving that Windows tells
        // then tells nothing, the pen's pointer being the mouse's.
        pen(WM_POINTERENTER);
        state.inside.set(true);
        assert_eq!(state.message(WM_MOUSELEAVE, 0, 0), Some(0));
        assert!(!state.inside.get(), "the mouse's leaving is followed again");
        assert_eq!(leaves(), 0);
        // The pen gone, the mouse alone: its leaving is told.
        pen(WM_POINTERLEAVE);
        assert_eq!(state.message(WM_MOUSELEAVE, 0, 0), Some(0));
        assert_eq!(leaves(), 1);
        assert!(state.pending.get());
    }

    /// A host that counts its turns and its session's ends, and panics in each turn where
    /// `panics` says.
    struct Host {
        turns: Rc<Cell<u32>>,
        panics: bool,
        ends: Rc<Cell<u32>>,
    }

    impl Turn for Host {
        fn turn(&mut self, _: &mut dyn running::Platform, _: Happened) -> Control {
            self.turns.set(self.turns.get() + 1);
            assert!(!self.panics, "the host's turn panics");
            Control::Wait(None)
        }

        fn session_ends(&mut self) -> i32 {
            self.ends.set(self.ends.get() + 1);
            0
        }
    }

    #[test]
    fn the_sessions_end_is_never_held_back_and_ends_the_application_once() {
        let ends = Rc::new(Cell::new(0));
        let mut host = Host {
            turns: Rc::new(Cell::new(0)),
            panics: false,
            ends: Rc::clone(&ends),
        };
        let state = State::new(std::ptr::null_mut(), None, std::ptr::null_mut());
        // Asked: yes at once, the host not called.
        assert_eq!(state.message(WM_QUERYENDSESSION, 0, 0), Some(1));
        // Another program held it back: the session goes on.
        assert_eq!(state.message(WM_ENDSESSION, 0, 0), Some(0));
        assert!(!state.ended.get());
        // No wait lends the host: nothing to call.
        assert_eq!(state.end_host(), None);
        let lent: NonNull<dyn Turn> = NonNull::<Host>::from(&mut host);
        state.host.set(Some(lent));
        // Within the host's own turn: not called again within it.
        state.turning.set(true);
        assert_eq!(state.end_host(), None);
        assert_eq!(ends.get(), 0);
        state.turning.set(false);
        // A panic held by the layer: a clean end would hide it.
        *state.panic.borrow_mut() = Some(Box::new("held"));
        assert_eq!(state.end_host(), None);
        drop(state.panic.take());
        // Lent: its last call, its status answered, the host free again.
        assert_eq!(state.end_host(), Some(0));
        assert_eq!(ends.get(), 1);
        assert!(!state.turning.get());
        // An installer's Restart Manager: the run ends, the host not called; once for the
        // process, as each window is told.
        assert_eq!(
            state.message(WM_ENDSESSION, 1, ENDSESSION_CLOSEAPP as LPARAM),
            Some(0)
        );
        assert!(state.ended.get(), "the run ends");
        assert_eq!(ends.get(), 1);
        state.ended.set(false);
        assert_eq!(
            state.message(WM_ENDSESSION, 1, ENDSESSION_CLOSEAPP as LPARAM),
            Some(0)
        );
        assert!(!state.ended.get(), "told once for the process");
    }

    #[test]
    fn the_signal_asked_while_hidden_waits_until_nothing_hides_the_window() {
        let state = State::new(std::ptr::null_mut(), None, std::ptr::null_mut());
        let display = |value: u32| {
            #[repr(C)]
            struct Told {
                setting: POWERBROADCAST_SETTING,
                rest: [u8; 4],
            }
            let mut told = Told {
                setting: POWERBROADCAST_SETTING {
                    PowerSetting:
                        windows_sys::Win32::System::SystemServices::GUID_SESSION_DISPLAY_STATUS,
                    DataLength: 4,
                    Data: [0],
                },
                rest: [0; 4],
            };
            // SAFETY: the setting's data and the bytes after it, four in all.
            unsafe {
                std::ptr::addr_of_mut!(told.setting.Data)
                    .cast::<u32>()
                    .write_unaligned(value);
            }
            state.message(
                WM_POWERBROADCAST,
                PBT_POWERSETTINGCHANGE as WPARAM,
                std::ptr::addr_of!(told) as LPARAM,
            )
        };
        let lock = |locked: bool| {
            let change = if locked {
                WTS_SESSION_LOCK
            } else {
                WTS_SESSION_UNLOCK
            };
            state.message(WM_WTSSESSION_CHANGE, change as WPARAM, 0)
        };
        // Shown: the signal is asked of its thread at once.
        running::Platform::ask_signal(&mut View(&state), WindowId::FIRST);
        assert!(!state.signal_held.get());
        // Locked: held.
        assert_eq!(lock(true), Some(0));
        running::Platform::ask_signal(&mut View(&state), WindowId::FIRST);
        assert!(state.signal_held.get());
        // The display off too, then the session unlocked: still hidden, still held.
        assert_eq!(display(0), Some(1));
        assert_eq!(lock(false), Some(0));
        assert!(state.signal_held.get());
        // Dimmed, the display shows: nothing hides the window, the signal is asked again.
        display(2);
        assert!(!state.signal_held.get());
        assert!(!state.hiding.get().hides());
    }

    #[test]
    fn windows_notice_of_a_resume_turns_the_loop() {
        let state = State::new(std::ptr::null_mut(), None, std::ptr::null_mut());
        assert_eq!(
            state.message(WM_POWERBROADCAST, PBT_APMSUSPEND as WPARAM, 0),
            Some(1)
        );
        assert!(!state.pending.get());
        assert_eq!(
            state.message(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as WPARAM, 0),
            Some(1)
        );
        assert!(state.pending.get(), "the wait ends");
        // Under a second since the suspend's notice, the clocks alike: no resume told.
        assert_eq!(state.happened().resumed, None);
    }

    /// The state of a window, none made, within Win32's modal loop, something come for `host`,
    /// whom the layer's wait lends: the procedure's next message turns it.
    fn in_a_modal_loop(host: &mut Host) -> State {
        let state = State::new(std::ptr::null_mut(), None, std::ptr::null_mut());
        state.modal.set(1);
        state.pending.set(true);
        let lent: NonNull<dyn Turn> = NonNull::<Host>::from(host);
        state.host.set(Some(lent));
        state
    }

    #[test]
    fn a_modal_loop_turns_nothing_while_a_panic_is_held() {
        let turns = Rc::new(Cell::new(0));
        let mut host = Host {
            turns: Rc::clone(&turns),
            ends: Rc::new(Cell::new(0)),
            panics: false,
        };
        let state = in_a_modal_loop(&mut host);
        // A panic of the layer's own handling of a message, which the procedure holds.
        *state.panic.borrow_mut() = Some(Box::new("held"));
        // The modal loop's next message, the procedure's own `WM_CANCELMODE` that ends it among
        // them, neither turns the host nor resumes the panic: the layer's wait does.
        let turned = catch_unwind(AssertUnwindSafe(|| state.turn_within()));
        assert!(turned.is_ok(), "the panic was resumed in the modal loop");
        assert_eq!(turns.get(), 0);
        assert!(state.panic.take().is_some(), "the panic is held no more");
        // Once it is resumed, the modal loop turns the host again.
        state.turn_within();
        assert_eq!(turns.get(), 1);
    }

    #[test]
    fn a_host_that_panics_in_a_modal_loop_is_turned_no_more_while_its_panic_is_held() {
        let turns = Rc::new(Cell::new(0));
        let mut host = Host {
            turns: Rc::clone(&turns),
            panics: true,
            ends: Rc::new(Cell::new(0)),
        };
        let state = in_a_modal_loop(&mut host);
        let payload = catch_unwind(AssertUnwindSafe(|| state.turn_within()))
            .expect_err("the host's turn panics");
        // The turn ended with its unwinding.
        assert!(!state.turning.get(), "the turn is still marked as running");
        // Held as the procedure holds it, which ends the modal loop: the message that ends it
        // neither turns the host nor resumes the panic.
        *state.panic.borrow_mut() = Some(payload);
        state.pending.set(true);
        let turned = catch_unwind(AssertUnwindSafe(|| state.turn_within()));
        assert!(turned.is_ok(), "the panic was resumed in the modal loop");
        assert_eq!(turns.get(), 1);
    }
}
