//! A window of the layer on Windows: its values, and its procedure's handling of its messages.
//!
//! Each window's state lives in an `Rc` that its procedure takes for each message
//! (`super::procedure`), and changes only through cells: the procedure runs within the layer's
//! calls of Win32 and within the host's own, so that no borrow is held across a call that may send
//! a message, of this window or of another. What belongs to the run, the inputs in their order,
//! the keyboard, the modal loops, the threads, lives in [`Run`].

#![expect(unsafe_code, reason = "Win32's calls, through windows-sys")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use uwui_time::{EventTime, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient,
    ValidateRect,
};
use windows_sys::Win32::System::Power::POWERBROADCAST_SETTING;
use windows_sys::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    HKL, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Input::Pointer::{GetPointerInfo, GetPointerType, POINTER_INFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetMessageExtraInfo, GetMessageTime, GetWindowLongPtrW,
    GetWindowPlacement, HCURSOR, HTCLIENT, HWND_TOP, MINMAXINFO, PBT_APMRESUMEAUTOMATIC,
    PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE, PT_POINTER, SET_WINDOW_POS_FLAGS, SIZE_MINIMIZED,
    SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SetCursor, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos,
    WA_INACTIVE, WINDOWPLACEMENT, WINDOWPOS, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CLOSE,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_ENTERMENULOOP, WM_ENTERSIZEMOVE,
    WM_ERASEBKGND, WM_EXITMENULOOP, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_INPUTLANGCHANGE,
    WM_KILLFOCUS, WM_PAINT, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERENTER,
    WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WM_POWERBROADCAST, WM_QUERYENDSESSION,
    WM_SETCURSOR, WM_SETFOCUS, WM_SIZE, WM_SYSCOMMAND, WM_WINDOWPOSCHANGED, WM_WTSSESSION_CHANGE,
    WM_XBUTTONDOWN, WM_XBUTTONUP, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE, WTS_SESSION_LOCK,
    WTS_SESSION_UNLOCK,
};

use super::life::{self, Hidden, Hiding, Notices};
use super::pointer::{self, Held};
use super::touch::{self, Point, Pointers};
use super::{DPI_OF_ONE, Modal, Run, WM_MOUSELEAVE, keyboard};
use crate::clock;
use crate::win32_cover as rules;
use crate::win32_keys::{
    Keystroke, WM_CHAR, WM_DEADCHAR, WM_KEYDOWN, WM_KEYUP, WM_SYSCHAR, WM_SYSDEADCHAR,
    WM_SYSKEYDOWN, WM_SYSKEYUP, keeps_the_menu_closed,
};
use crate::{Configured, Drawn, Input, WindowHappened, WindowId};

/// How far a deadline may lie for the cover's watch to go on across a wait without a signal asked:
/// frames drawn just in time, again after a frame without an image, or on a timer of the
/// interface's, as a caret's blink, keep their window watched, so that a hold can be confirmed.
const WATCHED_ACROSS: Duration = Duration::from_secs(1);

/// The size in logical pixels, at `scale`, of the client area of a window `outer` physical pixels
/// wide and high, its frame `frame` of them.
pub(super) fn logical_size(outer: [i32; 2], frame: [i32; 2], scale: f64) -> [f64; 2] {
    [0, 1].map(|side| f64::from((outer[side] - frame[side]).max(0)) / scale)
}

/// `logical` pixels in physical ones, at `scale`, rounded.
pub(super) fn pixels_at(logical: [f64; 2], scale: f64) -> [u32; 2] {
    logical.map(|side| (side * scale).round() as u32)
}

/// What came to the window since the host's last turn, which its procedure gathers.
#[derive(Default)]
struct Told {
    configured: Option<Configured>,
    drawn: Option<Drawn>,
    close: bool,
    signal: Option<Instant>,
}

/// What a window's filling its display without borders put aside, to bring it back.
#[derive(Clone, Copy)]
struct Restore {
    style: isize,
    placement: WINDOWPLACEMENT,
    /// The client's size in its place, in logical pixels.
    size: [f64; 2],
}

/// A window and all that its procedure reaches of its own.
pub(super) struct Window {
    pub(super) run: Rc<Run>,
    pub(super) id: WindowId,
    hwnd: Cell<HWND>,
    /// The display's dots an inch, 96 at a scale of 1.
    pub(super) dpi: Cell<u32>,
    /// How the window's images were last told drawn.
    drawn: Cell<Drawn>,
    /// Whether the host was told the window sized, which its first turn after it opened tells.
    pub(super) told_sized: Cell<bool>,
    told: RefCell<Told>,
    /// The reasons that hide the window, which then holds its signal.
    pub(super) hiding: Cell<Hiding>,
    /// The window's registrations for the system's notices, undone before it goes.
    pub(super) notices: RefCell<Option<Notices>>,
    /// The smallest size asked, in logical pixels.
    pub(super) min_size: Cell<Option<[u32; 2]>>,
    /// Set while the window fills its display.
    restore: Cell<Option<Restore>>,
    pub(super) cursor: Cell<HCURSOR>,
    /// Whether the mouse lies in the window, its leaving followed.
    pub(super) inside: Cell<bool>,
    held: RefCell<Held>,
    /// The fingers and the pen, from their pointer messages.
    pub(super) pointers: RefCell<Pointers>,
    /// The signal asked while the window is hidden, asked again as it shows.
    pub(super) signal_held: Cell<bool>,
    /// Whether the host waits for the signal that it asked, given or held: it draws.
    pub(super) awaiting: Cell<bool>,
    /// The display whose thread it last asked a refresh of, by its number.
    pub(super) display: Cell<Option<usize>>,
    /// The count of that thread's refreshes as it asked, none once given one or while it asks none:
    /// a later refresh is its.
    pub(super) asked_after: Cell<Option<u64>>,
    /// What the cover's thread was last told: whether the host draws and nothing but a cover hides
    /// the window.
    cover_draws: Cell<bool>,
    /// Whether the person moves or sizes the window, within Win32's modal loop.
    sizing: Cell<bool>,
    pub(super) images: Cell<u64>,
}

impl Window {
    /// The state of the window `id` of `run`, yet to be made, its smallest size asked `min_size`,
    /// its cursor `cursor`; hidden as the run knows the session to be locked.
    pub(super) fn new(
        run: Rc<Run>,
        id: WindowId,
        min_size: Option<[u32; 2]>,
        cursor: HCURSOR,
    ) -> Self {
        let hiding = Hiding::default().with(Hidden::Locked, run.locked.get());
        Self {
            run,
            id,
            hwnd: Cell::new(std::ptr::null_mut()),
            dpi: Cell::new(96),
            drawn: Cell::new(Drawn {
                pixels: [1, 1],
                scale: 1.0,
            }),
            told_sized: Cell::new(false),
            told: RefCell::default(),
            hiding: Cell::new(hiding),
            notices: RefCell::new(None),
            min_size: Cell::new(min_size),
            restore: Cell::new(None),
            cursor: Cell::new(cursor),
            inside: Cell::new(false),
            held: RefCell::default(),
            pointers: RefCell::default(),
            signal_held: Cell::new(false),
            awaiting: Cell::new(false),
            display: Cell::new(None),
            asked_after: Cell::new(None),
            cover_draws: Cell::new(false),
            sizing: Cell::new(false),
            images: Cell::new(0),
        }
    }

    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd.get()
    }

    /// Set as Windows makes the window, at `WM_NCCREATE`.
    pub(super) fn made(&self, hwnd: HWND) {
        self.hwnd.set(hwnd);
    }

    pub(super) fn drawn(&self) -> Drawn {
        self.drawn.get()
    }

    fn scale(&self) -> f64 {
        f64::from(self.dpi.get()) / DPI_OF_ONE
    }

    /// What came to the window since the last turn, if anything did.
    pub(super) fn happened(&self) -> Option<WindowHappened> {
        let told = std::mem::take(&mut *self.told.borrow_mut());
        let window = WindowHappened {
            configured: told.configured,
            drawn: told.drawn,
            close_asked: told.close,
            signal: told.signal,
            presentations: Vec::new(),
            exposed: false,
        };
        (window.configured.is_some()
            || window.drawn.is_some()
            || window.close_asked
            || window.signal.is_some())
        .then_some(window)
    }

    /// The refresh that the window's display's thread told, at `at`, given: the host's wait ends.
    pub(super) fn signalled(&self, at: Instant) {
        self.asked_after.set(None);
        self.awaiting.set(false);
        self.told.borrow_mut().signal = Some(at);
        self.run.pending.set(true);
    }

    /// Asks the thread of the display that holds the window for its next refresh, the one routine
    /// that does: the window then waits for a refresh that comes after this ask.
    pub(super) fn ask_refresh(&self) {
        // SAFETY: the live window; the call answers a display always.
        let monitor = unsafe { MonitorFromWindow(self.hwnd(), MONITOR_DEFAULTTONEAREST) };
        match self.run.ask_refresh(monitor) {
            Some((display, count)) => {
                self.display.set(Some(display));
                self.asked_after.set(Some(count));
            }
            // No thread: given at once, so that the window never waits for nothing.
            None => self.signalled(clock::now()),
        }
    }

    /// Tells the cover's thread whether the host draws and nothing but a cover hides the window,
    /// where that changed: its hooks live only while a window does.
    pub(super) fn tell_cover(&self, draws: bool) {
        if self.cover_draws.get() != draws {
            self.cover_draws.set(draws);
            self.run.with_cover(|cover| cover.draws(self.id, draws));
        }
    }

    /// The host waits for `deadline`, none for none: where the window awaits no signal and no
    /// deadline comes within [`WATCHED_ACROSS`], it rests, and the cover's thread forgets its watch,
    /// the window seen.
    pub(super) fn waits(&self, deadline: Option<Instant>) {
        let soon =
            deadline.is_some_and(|at| at.saturating_duration_since(clock::now()) <= WATCHED_ACROSS);
        if !self.awaiting.get() && !soon {
            self.tell_cover(false);
        }
    }

    /// Tells the cover's thread that something of the window's own can only have uncovered it,
    /// while it watches.
    fn uncovered(&self) {
        if self.cover_draws.get() {
            self.run.with_cover(|cover| cover.uncovered(self.id));
        }
    }

    /// Tells the cover's thread an event of this window, of `kind` as a WinEvent's, for the other
    /// windows' watches.
    pub(super) fn own_event(&self, kind: u32) {
        self.run
            .with_cover(|cover| cover.own_event(kind, self.hwnd()));
    }

    /// Tells that `reason` hides the window, or no longer does: the signal asked while it was hidden
    /// is asked again once nothing hides it.
    pub(super) fn hide(&self, reason: Hidden, hides: bool) {
        let was = self.hiding.get();
        let now = was.with(reason, hides);
        self.hiding.set(now);
        if !was.hides() && now.hides() && self.asked_after.take().is_some() {
            // A refresh asked before it hid is not given: held as one asked while hidden.
            self.signal_held.set(true);
        }
        if was.hides() && !now.hides() && self.signal_held.take() {
            self.ask_refresh();
        }
        if now.hides_but_covered() {
            self.tell_cover(false);
        } else if self.awaiting.get() {
            self.tell_cover(true);
        }
    }

    /// The host asks the signal for the window's image presented next: its number.
    pub(super) fn ask_signal(&self) -> u64 {
        let image = self.images.get();
        self.images.set(image + 1);
        // This ask takes the place of one held, which the verdict healed below would ask again.
        self.signal_held.set(false);
        // The cover's verdict, read again: a message of it that a full queue lost is healed here.
        if let Some(covered) = self.run.with_cover(|cover| cover.covered(self.id))
            && covered != self.hiding.get().has(Hidden::Covered)
        {
            self.hide(Hidden::Covered, covered);
        }
        self.awaiting.set(true);
        if self.hiding.get().hides() {
            // Held: no refresh is asked, and none is given.
            self.asked_after.set(None);
            self.signal_held.set(true);
        } else {
            self.ask_refresh();
        }
        self.tell_cover(!self.hiding.get().hides_but_covered());
        image
    }

    /// The window's client area, in physical pixels.
    pub(super) fn client_pixels(&self) -> [u32; 2] {
        let mut rect = RECT::default();
        // SAFETY: the window is live while its state is reached, and the rectangle a live one.
        unsafe { GetClientRect(self.hwnd(), &raw mut rect) };
        [rect.right - rect.left, rect.bottom - rect.top]
            .map(|side| u32::try_from(side).unwrap_or(0))
    }

    /// The window's outer size that gives a client area of `pixels`, at its display's scale.
    pub(super) fn outer(&self, pixels: [u32; 2]) -> [i32; 2] {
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
    pub(super) fn physical(&self, logical: [u32; 2]) -> [u32; 2] {
        pixels_at(logical.map(f64::from), self.scale())
    }

    /// Tells the host the window's size, and how its images are drawn where that changed.
    pub(super) fn tell_size(&self) {
        if self.hiding.get().has(Hidden::Minimized) {
            return;
        }
        let pixels = self.client_pixels().map(|side| side.max(1));
        let scale = self.scale();
        let size = pixels.map(|side| ((f64::from(side) / scale).round() as u32).max(1));
        let drawn = Drawn { pixels, scale };
        let mut told = self.told.borrow_mut();
        told.configured = Some(Configured::drawn_by_platform(
            size,
            self.restore.get().is_some(),
        ));
        if self.drawn.get() != drawn {
            self.drawn.set(drawn);
            told.drawn = Some(drawn);
        }
        self.run.pending.set(true);
    }

    /// Gives the host `input`, timed by its message.
    fn input(&self, input: Input) {
        // SAFETY: the call reads the calling thread's last message, the one handled.
        let millis = unsafe { GetMessageTime() } as u32;
        let at = self.run.anchor.borrow_mut().time(millis, clock::now());
        self.run.tell(self.id, EventTime::anchored(at), [input]);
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
        self.run.keys.borrow_mut().message(
            stroke,
            next,
            state,
            &self.run.layout.borrow(),
            keyboard::scan_of,
            &mut told,
        );
        self.run.tell_keys(self.id, told);
    }

    /// The window took the keyboard's focus, or lost it.
    fn focus(&self, focused: bool) {
        let mut told = Vec::new();
        self.run.keys.borrow_mut().focus(
            focused,
            keyboard::key_state(),
            &self.run.layout.borrow(),
            &mut told,
        );
        self.run.focused.set(focused.then_some(self.id));
        self.run.tell_keys(self.id, told);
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
        self.run
            .tell(self.id, EventTime::received(received), inputs.received);
        self.run
            .tell(self.id, touch::stamped(counted, received), inputs.timed);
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
            self.run
                .tell(self.id, EventTime::received(clock::now()), [input]);
            return Some(0);
        }
        let mut kind = PT_POINTER;
        // SAFETY: a live value, which the call writes.
        let read = unsafe { GetPointerType(id, &raw mut kind) } != 0;
        (read && touch::device(kind).is_some()).then_some(0)
    }

    /// Handles `message`; none to leave it to Windows' own handling.
    pub(super) fn message(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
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
                    self.run
                        .tell(self.id, EventTime::received(clock::now()), released);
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
                self.run.pending.set(true);
                Some(0)
            }
            WM_SIZE => {
                let minimized = wparam == SIZE_MINIMIZED as usize;
                let was = self.hiding.get().has(Hidden::Minimized);
                self.hide(Hidden::Minimized, minimized);
                if minimized != was {
                    self.own_event(if minimized {
                        rules::EVENT_SYSTEM_MINIMIZESTART
                    } else {
                        rules::EVENT_SYSTEM_MINIMIZEEND
                    });
                }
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
                let kind = if message == WM_ENTERSIZEMOVE {
                    Modal::SizeMove
                } else {
                    Modal::Menu
                };
                self.run.modal_entered(self.hwnd(), kind);
                if kind == Modal::SizeMove {
                    // Seen while the person moves it: nothing is walked until it ends; for the
                    // other windows, another window that the person moves.
                    self.sizing.set(true);
                    self.run.with_cover(|cover| cover.own_moving(self.id, true));
                    self.own_event(rules::EVENT_SYSTEM_MOVESIZESTART);
                }
                None
            }
            WM_EXITSIZEMOVE | WM_EXITMENULOOP => {
                let kind = if message == WM_EXITSIZEMOVE {
                    Modal::SizeMove
                } else {
                    Modal::Menu
                };
                self.run.modal_exited(self.hwnd(), kind);
                if kind == Modal::SizeMove {
                    self.sizing.set(false);
                    self.run
                        .with_cover(|cover| cover.own_moving(self.id, false));
                    self.own_event(rules::EVENT_SYSTEM_MOVESIZEEND);
                }
                // The loop took the keys meanwhile, their releases among them.
                let mut told = Vec::new();
                self.run.keys.borrow_mut().modal_ended(
                    keyboard::key_state(),
                    &self.run.layout.borrow(),
                    &mut told,
                );
                self.run.tell_keys(self.id, told);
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
                // Its parameter is the new layout, the thread's, which every window types with.
                *self.run.layout.borrow_mut() = keyboard::table(lparam as HKL);
                None
            }
            // The swap chain draws all of the window: nothing to erase or paint.
            WM_ERASEBKGND => Some(1),
            WM_PAINT => {
                // SAFETY: the live window, all of which is drawn.
                unsafe { ValidateRect(self.hwnd(), std::ptr::null()) };
                Some(0)
            }
            // Raised by the person or by a program: it lies above what covered it, and may now
            // cover the other windows.
            WM_ACTIVATE => {
                if u32::from((wparam & 0xFFFF) as u16) != WA_INACTIVE {
                    self.run.last_active.set(Some(self.id));
                    self.uncovered();
                    self.own_event(rules::EVENT_SYSTEM_FOREGROUND);
                }
                None
            }
            WM_WINDOWPOSCHANGED => {
                // SAFETY: Windows gives the window's new place, live during the message.
                let placed = unsafe { &*(lparam as *const WINDOWPOS) };
                let unchanged = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
                let changed = placed.flags & unchanged != unchanged;
                // Moved or sized, or brought before others: what covered it may not now.
                if !self.sizing.get() && changed {
                    self.uncovered();
                }
                // For the other windows, during a drag too: a move that the hooks would have told
                // of another program's window.
                if placed.flags & SWP_SHOWWINDOW != 0 {
                    self.own_event(rules::EVENT_OBJECT_SHOW);
                } else if placed.flags & SWP_HIDEWINDOW != 0 {
                    self.own_event(rules::EVENT_OBJECT_HIDE);
                }
                if changed {
                    self.own_event(rules::EVENT_OBJECT_LOCATIONCHANGE);
                }
                // Windows' own handling sends `WM_SIZE` and `WM_MOVE`.
                None
            }
            WM_POWERBROADCAST => {
                // Each window is told: the run's suspends take it once.
                match wparam as u32 {
                    PBT_APMSUSPEND => self.run.suspends.borrow_mut().suspending(),
                    PBT_APMRESUMEAUTOMATIC => {
                        self.run.suspends.borrow_mut().notified();
                        self.run.pending.set(true);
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
                    WTS_SESSION_LOCK => {
                        self.run.locked.set(true);
                        self.hide(Hidden::Locked, true);
                    }
                    WTS_SESSION_UNLOCK => {
                        self.run.locked.set(false);
                        self.hide(Hidden::Locked, false);
                    }
                    _ => {}
                }
                Some(0)
            }
            // Never held back: the application's `stop` comes at the end itself.
            WM_QUERYENDSESSION => Some(1),
            WM_ENDSESSION => Some(self.run.session_ends(self.hwnd(), wparam != 0, lparam)),
            WM_DISPLAYCHANGE => {
                // A display's mode or the displays changed: the signals read their periods again,
                // and what covers the window is walked again.
                self.run.displays_changed();
                self.uncovered();
                None
            }
            _ => None,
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
    pub(super) fn set_fullscreen(&self, fullscreen: bool) {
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
                // Not activated during a modal loop of the program's, which it would end.
                self.fill_monitor(if self.run.in_modal() {
                    SWP_NOACTIVATE
                } else {
                    0
                });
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
