//! A window of AppKit's and its view, whose Metal layer the host draws into: its size and scale,
//! its frames' signal, the mouse, its closing asked.
//!
//! *A change of size* is drawn within itself: from its first notice to its end, the view's layer
//! presents within Core Animation's transactions, and each size turns the host at once, from
//! `setFrameSize:`, so that the window's new edge and the image of its size show together. Every
//! image of the change goes that way, the ticks' too: an image presented at once between two that
//! wait for their transaction holds the thread for a second. Once it ends, the images go at once
//! again, and one more is drawn. The window's first image is drawn the same way, before the window
//! shows, so that it never shows empty.
//!
//! The images of one transaction wait for its commit, and the layer has three: a size draws at once
//! only where no other did since the last commit, and the last of several that AppKit gives in a
//! row is drawn just before the commit. More would wait for good, for wgpu waits for a free image
//! without a limit.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSBackingStoreType, NSEvent, NSEventModifierFlags, NSTrackingArea, NSTrackingAreaOptions,
    NSView, NSViewLayerContentsPlacement, NSViewLayerContentsRedrawPolicy, NSWindow,
    NSWindowDelegate, NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_foundation::{
    NSNotification, NSObjectProtocol, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize,
    NSString,
};
use objc2_quartz_core::{CADisplayLink, CALayer, CAMetalLayer};
use uwui_time::Instant;

use super::Run;
use super::run_loop::ZOOM_MODE;
use crate::appkit_pointer::{Mouse, scrolled};
use crate::{Configured, Drawn, Input, Opening, WindowHappened, WindowId, clock};

/// A change of the window's size that lasts, its images drawn within it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// The person's own, until AppKit tells its end.
    Live,
    /// The program's or the system's, and the window's opening: until a refresh of the display
    /// comes with no size since the last one; whether one came.
    Sized(bool),
}

/// A window, from its opening to the host's letting go of it.
pub(super) struct Window {
    pub(super) id: WindowId,
    pub(super) ns: Retained<NSWindow>,
    view: Retained<View>,
    layer: Retained<CAMetalLayer>,
    /// The display's refreshes while the window waits for one, paused otherwise; made as the
    /// window shows, and again each time that it does.
    link: RefCell<Option<Retained<CADisplayLink>>>,
    /// The size of the window's content, in logical pixels.
    size: Cell<NSSize>,
    scale: Cell<f64>,
    change: Cell<Option<Change>>,
    /// Whether a size drew at once since Core Animation last committed.
    drew_at_once: Cell<bool>,
    /// Whether the window was asked to show, its first image drawn.
    shown: Cell<bool>,
    /// Whether some of the window shows on a display, as AppKit last told.
    visible: Cell<bool>,
    /// Whether the host asked the signal of its last image, not told yet.
    asked: Cell<bool>,
    images: Cell<u64>,
    /// When the display last refreshed, as the link told.
    last_tick: Cell<Option<Instant>>,
    /// Whether the last tick came too late to be told.
    late: Cell<bool>,
    mouse: RefCell<Mouse>,
    /// Whether the host was told that the window opened.
    pub(super) told_sized: Cell<bool>,
    /// What the host is told at its next turn.
    told: RefCell<WindowHappened>,
}

impl Window {
    /// The window `id`, made as `opening` says, not shown yet.
    pub(super) fn new(run: &Rc<Run>, id: WindowId, opening: &Opening) -> Rc<Self> {
        let mtm = run.mtm;
        let [width, height] = opening.size.map(|side| f64::from(side.max(1)));
        let content = NSRect::new(NSPoint::ZERO, NSSize::new(width, height));
        // SAFETY: a new window, closed by the layer, which keeps it from freeing itself below.
        let ns = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                content,
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the layer keeps its own count of the window, which a close would give back too.
        unsafe { ns.setReleasedWhenClosed(false) };
        // The application's windows are its own to open: macOS brings none back.
        ns.setRestorable(false);
        ns.setTitle(&NSString::from_str(&opening.title));
        ns.center();
        let layer = CAMetalLayer::new();
        let view = View::new(mtm, content, Rc::downgrade(run), id, layer.clone());
        ns.setDelegate(Some(ProtocolObject::from_ref(&*view)));
        let window = Rc::new(Self {
            id,
            scale: Cell::new(ns.backingScaleFactor()),
            ns,
            view,
            layer,
            link: RefCell::default(),
            size: Cell::new(content.size),
            change: Cell::new(None),
            drew_at_once: Cell::new(false),
            shown: Cell::new(false),
            visible: Cell::new(false),
            asked: Cell::new(false),
            images: Cell::new(0),
            last_tick: Cell::new(None),
            late: Cell::new(false),
            mouse: RefCell::default(),
            told_sized: Cell::new(false),
            told: RefCell::default(),
        });
        window.set_min_size(opening.min_size);
        window.layer.setContentsScale(window.scale.get());
        window.change(Change::Sized(true));
        window.told.borrow_mut().configured = Some(window.configured());
        window
    }

    /// The view, which the host's surface is made on.
    pub(super) fn view(&self) -> &NSView {
        &self.view
    }

    pub(super) fn set_min_size(&self, size: Option<[u32; 2]>) {
        let [width, height] = size.unwrap_or_default().map(f64::from);
        self.ns.setContentMinSize(NSSize::new(width, height));
    }

    fn configured(&self) -> Configured {
        let NSSize { width, height } = self.size.get();
        let size = [width, height].map(|side| side.round().max(1.0) as u32);
        Configured::drawn_by_platform(size, false)
    }

    pub(super) fn drawn(&self) -> Drawn {
        let NSSize { width, height } = self.size.get();
        let scale = self.scale.get();
        Drawn {
            pixels: [width, height].map(|side| (side * scale).round().max(1.0) as u32),
            scale,
        }
    }

    /// What came to the window since the host's last turn.
    pub(super) fn happened(&self) -> Option<WindowHappened> {
        let told = self.told.take();
        let WindowHappened {
            configured,
            drawn,
            close_asked,
            signal,
            presentations: _,
            exposed,
        } = &told;
        let something =
            configured.is_some() || drawn.is_some() || *close_asked || signal.is_some() || *exposed;
        something.then_some(told)
    }

    /// Asks the signal for the image presented next, whose number it answers: the display's next
    /// refresh. The window's first image has the window shown, once the host's turn is done.
    pub(super) fn ask_signal(&self) -> u64 {
        self.asked.set(true);
        self.pace();
        let image = self.images.get();
        self.images.set(image + 1);
        image
    }

    /// Whether the window has its first image and was not asked to show: once.
    pub(super) fn to_show(&self) -> bool {
        self.images.get() > 0 && !self.shown.replace(true)
    }

    /// Shows the window, its first image in its view: in front, taking the keyboard.
    pub(super) fn show(&self) {
        self.ns.setContentView(Some(&self.view));
        self.ns.makeFirstResponder(Some(&self.view));
        self.link_again();
        self.ns.makeKeyAndOrderFront(None);
    }

    /// Makes the display's link again: one that an external display's sleep stopped never starts
    /// again by itself. Whether a refresh is waited for is the window's, not the link's.
    fn link_again(&self) {
        // SAFETY: the view answers `tick:`, which takes the link.
        let link = unsafe {
            self.view
                .displayLinkWithTarget_selector(&self.view, sel!(tick:))
        };
        link.setPaused(true);
        let run_loop = NSRunLoop::currentRunLoop();
        // SAFETY: a constant that Foundation defines; the main thread's own run loop.
        unsafe { link.addToRunLoop_forMode(&run_loop, NSRunLoopCommonModes) };
        // SAFETY: the main thread's own run loop.
        unsafe { link.addToRunLoop_forMode(&run_loop, &NSString::from_str(ZOOM_MODE)) };
        if let Some(before) = self.link.replace(Some(link)) {
            before.invalidate();
        }
        self.pace();
    }

    /// Has the display's refreshes told while the window waits for one, and no longer.
    fn pace(&self) {
        if let Some(link) = &*self.link.borrow() {
            let waits = self.asked.get() || matches!(self.change.get(), Some(Change::Sized(_)));
            link.setPaused(!waits);
        }
    }

    /// The display refreshed at `at`, its next refresh due at `next`: told where the host asked it.
    /// One that comes past the next refresh, after a long turn, waits for the one that follows it
    /// closely, but never twice in a row, so that a window whose every image is long still draws.
    fn ticked(&self, at: Instant, next: Instant) {
        if next <= clock::now() && !self.late.replace(true) {
            return;
        }
        self.late.set(false);
        self.last_tick.set(Some(at));
        match self.change.get() {
            Some(Change::Sized(true)) => self.change.set(Some(Change::Sized(false))),
            Some(Change::Sized(false)) => self.change_ended(),
            Some(Change::Live) | None => {}
        }
        if self.asked.replace(false) {
            self.told.borrow_mut().signal = Some(at);
        }
    }

    /// A change of size begins, or goes on: the images are drawn within it from now on.
    fn change(&self, change: Change) {
        if self.change.get() != Some(Change::Live) {
            self.change.set(Some(change));
        }
        self.layer.setPresentsWithTransaction(true);
        self.pace();
    }

    /// The change of size ended: the images go at once again, and one more is drawn, since the
    /// last within the change may be one that the display never had alone.
    fn change_ended(&self) {
        self.change.set(None);
        self.layer.setPresentsWithTransaction(false);
        self.draw_again();
    }

    /// Has the host draw at its next turn, as at a refresh.
    fn draw_again(&self) {
        let mut told = self.told.borrow_mut();
        told.exposed = true;
        told.signal = Some(self.last_tick.get().unwrap_or_else(clock::now));
    }

    /// The window's content has another size or scale: told with a signal, so that the host draws
    /// at once. It bears the time of the display's last refresh, the one that its motion follows.
    fn sized(&self) {
        self.draw_again();
        let mut told = self.told.borrow_mut();
        told.configured = Some(self.configured());
        told.drawn = Some(self.drawn());
    }

    /// AppKit gave the view the size `size`: whether it is another.
    fn resized(&self, size: NSSize) -> bool {
        if self.size.replace(size) == size {
            return false;
        }
        if self.shown.get() {
            self.change(Change::Sized(true));
        }
        self.sized();
        true
    }

    /// The window's display has another scale, or the window went to one that has: whether it does.
    /// Its image of that scale shows with it, as a size's does.
    fn rescaled(&self) -> bool {
        let scale = self.ns.backingScaleFactor();
        if self.scale.replace(scale) == scale {
            return false;
        }
        if self.shown.get() {
            self.change(Change::Sized(true));
        }
        self.layer.setContentsScale(scale);
        self.sized();
        true
    }

    /// The person let go of the border: the change ends as the program's do, once a refresh comes
    /// with no size since, for the last size's image may not be committed yet.
    fn live_ended(&self) {
        self.change.set(Some(Change::Sized(true)));
        self.pace();
    }

    /// Core Animation is about to commit: the next size may draw at once.
    pub(super) fn committing(&self) {
        self.drew_at_once.set(false);
    }

    /// Whether some of the window shows on a display, or none of it, as AppKit tells: as it shows,
    /// its link is made again, and the host draws, since an image given to a hidden window may
    /// have been dropped.
    fn occlusion_changed(&self) {
        let visible = self
            .ns
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible);
        if self.visible.replace(visible) == visible || !visible {
            return;
        }
        self.link_again();
        self.draw_again();
    }

    /// Shows the window in front, where its first image is drawn: one that waits for it comes in
    /// front as it shows.
    pub(super) fn to_front(&self) {
        if self.shown.get() {
            self.ns.makeKeyAndOrderFront(None);
        }
    }

    /// Whether the person holds the window by the mouse, as they drag it: macOS may move it by
    /// itself, no loop of AppKit's running, and would give the application no event of the mouse
    /// any more if the window went meanwhile.
    pub(super) fn held(&self) -> bool {
        primary_held() && {
            let (at, frame) = (NSEvent::mouseLocation(), self.ns.frame());
            let (x, y) = (at.x - frame.origin.x, at.y - frame.origin.y);
            (0.0..=frame.size.width).contains(&x) && (0.0..=frame.size.height).contains(&y)
        }
    }

    /// Whether a change of size by the person holds the thread within AppKit's own loop.
    pub(super) fn resizing(&self) -> bool {
        self.view.inLiveResize()
    }

    /// Lets go of what the window gives the layer, at once: from now on, nothing of AppKit's
    /// reaches the host through it. The window itself is closed by the caller, once no call of
    /// AppKit's runs on it.
    pub(super) fn let_go(&self) {
        if let Some(link) = self.link.take() {
            link.invalidate();
        }
        self.ns.setDelegate(None);
    }
}

/// Whether the mouse's primary button is held, wherever it was pressed.
pub(super) fn primary_held() -> bool {
    NSEvent::pressedMouseButtons() & 1 != 0
}

/// What a view of the layer's holds: its window's name, and the run that has the window.
struct Holds {
    run: Weak<Run>,
    window: WindowId,
    layer: Retained<CAMetalLayer>,
}

define_class!(
    // SAFETY: `NSView` asks nothing of its subclasses that this one does not do; `View` has no
    // `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "UwuiView"]
    #[ivars = Holds]
    struct View;

    // SAFETY: `NSObject`'s own.
    unsafe impl NSObjectProtocol for View {}

    // SAFETY: each method's signature is the one that AppKit declares.
    unsafe impl NSWindowDelegate for View {
        /// The host decides: AppKit closes nothing itself.
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _: &NSWindow) -> bool {
            self.told(|window| {
                window.told.borrow_mut().close_asked = true;
                true
            });
            false
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn occlusion(&self, _: &NSNotification) {
            self.told(|window| {
                window.occlusion_changed();
                window.visible.get()
            });
        }
    }

    impl View {
        /// Metal's layer as the view's own, which the host's surface then takes as it is.
        #[unsafe(method_id(makeBackingLayer))]
        fn make_backing_layer(&self) -> Retained<CALayer> {
            Retained::into_super(self.ivars().layer.clone())
        }

        /// Points counted from the top left, as the host counts them.
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        /// The host is turned here, so that its image of the new size reaches the display with the
        /// window's new edge.
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: `NSView`'s own method, as this one is called.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.at_once(|window| window.resized(size));
        }

        #[unsafe(method(viewWillStartLiveResize))]
        fn live_resize_starts(&self) {
            // SAFETY: as above.
            let _: () = unsafe { msg_send![super(self), viewWillStartLiveResize] };
            self.on_window(|_, window| window.change(Change::Live));
        }

        #[unsafe(method(viewDidEndLiveResize))]
        fn live_resize_ends(&self) {
            // SAFETY: as above.
            let _: () = unsafe { msg_send![super(self), viewDidEndLiveResize] };
            self.on_window(|_, window| window.live_ended());
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn backing_changed(&self) {
            // SAFETY: as above.
            let _: () = unsafe { msg_send![super(self), viewDidChangeBackingProperties] };
            self.at_once(Window::rescaled);
        }

        /// The display's refresh, asked by [`Window::pace`].
        #[unsafe(method(tick:))]
        fn tick(&self, link: &CADisplayLink) {
            self.on_window(|run, window| {
                let received = clock::now();
                let at = run.on_host(link.timestamp(), received);
                let next = run.on_host(link.targetTimestamp(), received).max(at);
                window.ticked(at, next);
                window.pace();
                if window.told.borrow().signal.is_some() {
                    run.tell();
                }
            });
        }

        /// Taken, for AppKit sounds an alert at a key that nothing takes; read at M6d.7d3.
        #[unsafe(method(keyDown:))]
        fn key_down(&self, _: &NSEvent) {}

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, event: &NSEvent) {
            self.mouse(event, |mouse, at| {
                mouse.entered();
                mouse.moved(at, NSEvent::pressedMouseButtons() == 0)
            });
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, event: &NSEvent) {
            self.mouse(event, |mouse, _| mouse.exited().into_iter().collect());
        }

        /// AppKit gives a move only while no button is held, and a drag otherwise.
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.mouse(event, |mouse, at| mouse.moved(at, true));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.mouse(event, |mouse, at| mouse.moved(at, false));
        }

        #[unsafe(method(rightMouseDragged:))]
        fn right_mouse_dragged(&self, event: &NSEvent) {
            self.mouse(event, |mouse, at| mouse.moved(at, false));
        }

        #[unsafe(method(otherMouseDragged:))]
        fn other_mouse_dragged(&self, event: &NSEvent) {
            self.mouse(event, |mouse, at| mouse.moved(at, false));
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.button(event, true);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.button(event, true);
        }

        #[unsafe(method(otherMouseDown:))]
        fn other_mouse_down(&self, event: &NSEvent) {
            self.button(event, true);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.button(event, false);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.button(event, false);
        }

        #[unsafe(method(otherMouseUp:))]
        fn other_mouse_up(&self, event: &NSEvent) {
            self.button(event, false);
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            self.on_window(|run, window| {
                let scroll = scrolled(
                    event.scrollingDeltaX(),
                    event.scrollingDeltaY(),
                    event.hasPreciseScrollingDeltas(),
                    window.scale.get(),
                );
                run.tell_inputs(window.id, event.timestamp(), scroll);
            });
        }
    }
);

impl View {
    /// The view of `window`, which fills `frame`, drawn into `layer`.
    fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        run: Weak<Run>,
        window: WindowId,
        layer: Retained<CAMetalLayer>,
    ) -> Retained<Self> {
        let view = Self::alloc(mtm).set_ivars(Holds { run, window, layer });
        // SAFETY: `NSView`'s designated initializer.
        let view: Retained<Self> = unsafe { msg_send![super(view), initWithFrame: frame] };
        view.setWantsLayer(true);
        // An image of another size keeps its scale, from the top left, rather than be stretched.
        view.setLayerContentsPlacement(NSViewLayerContentsPlacement::TopLeft);
        view.setLayerContentsRedrawPolicy(NSViewLayerContentsRedrawPolicy::DuringViewResize);
        // The mouse followed over the whole view, whatever its size, in an inactive window too.
        // SAFETY: the view owns its area, which AppKit takes away with it, and answers its events.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                NSTrackingAreaOptions::MouseMoved
                    | NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect
                    | NSTrackingAreaOptions::EnabledDuringMouseDrag,
                Some(&view),
                None,
            )
        };
        view.addTrackingArea(&area);
        view
    }

    /// `act` on the view's window, its panic held by the run: nothing once the host let go of the
    /// window.
    fn on_window(&self, act: impl FnOnce(&Rc<Run>, &Window)) {
        let holds = self.ivars();
        let Some(run) = holds.run.upgrade() else {
            return;
        };
        run.guarded(|| {
            if let Some(window) = run.window(holds.window) {
                act(&run, &window);
            }
        });
    }

    /// What `act` reads of the window, told to the host where it answers so.
    fn told(&self, act: impl FnOnce(&Window) -> bool) {
        self.on_window(|run, window| {
            if act(window) {
                run.tell();
            }
        });
    }

    /// Turns the host at once where `act` answers that the window's content changed its size or its
    /// scale: once between two commits of Core Animation; the last change of several is drawn as
    /// the loop is about to wait, before the commit.
    fn at_once(&self, act: impl FnOnce(&Window) -> bool) {
        self.on_window(|run, window| {
            if act(window) {
                run.tell();
                if !window.drew_at_once.replace(true) {
                    run.turn();
                }
            }
        });
    }

    /// Tells the host what `act` makes of the mouse's `event`, at the pointer's place in the
    /// window's physical pixels.
    fn mouse(&self, event: &NSEvent, act: impl FnOnce(&mut Mouse, [f32; 2]) -> Vec<Input>) {
        self.on_window(|run, window| {
            let at = self.convertPoint_fromView(event.locationInWindow(), None);
            let scale = window.scale.get();
            let at = [at.x, at.y].map(|side| (side * scale) as f32);
            let told = act(&mut window.mouse.borrow_mut(), at);
            run.tell_inputs(window.id, event.timestamp(), told);
        });
    }

    fn button(&self, event: &NSEvent, down: bool) {
        let number = event.buttonNumber();
        let control = event
            .modifierFlags()
            .contains(NSEventModifierFlags::Control);
        self.mouse(event, |mouse, _| {
            if down {
                mouse.pressed(number, control).into_iter().collect()
            } else {
                mouse.released(number)
            }
        });
    }
}
