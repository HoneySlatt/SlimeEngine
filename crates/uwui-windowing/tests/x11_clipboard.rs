//! The clipboard of X11's layer against another client, which the tests play: the program that
//! reads the text, the one that holds it, and the desktop's clipboard manager, well and badly
//! behaved. `test = false`: it needs the server that `DISPLAY` names, never the person's own, and
//! runs in the series' column of X11 (`scripts/compositors.sh x11`), `WAYLAND_DISPLAY` unset, one
//! test at a time (`--test-threads=1`), its keys typed through `xdotool`.
//!
//! The program waits for nothing but the platform: what a test sees of it came without a timer.

#![cfg(target_os = "linux")]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, LazyLock};
use std::task::Waker;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use uwui_windowing::{Control, Drawn, Handler, Happened, Input, Layer, Stopped, WindowId};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, PropMode,
    Property, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// How long a test waits for what must come at once: long for a loaded machine.
const SOON: Duration = Duration::from_secs(3);
/// How long the layer waits for a program that says nothing.
const SILENT: Duration = Duration::from_secs(5);
/// The most that the layer writes on one property.
const PIECE: usize = 390 << 10;
/// The most that the layer reads.
const MOST_READ: usize = 16 << 20;

/// A client that stays for the whole run: a server whose last client leaves starts again, and closes
/// the connections made meanwhile.
static STAYS: LazyLock<RustConnection> =
    LazyLock::new(|| x11rb::connect(None).expect("the X server").0);

/// What a test has the program do in one turn.
enum Do {
    Copy(String),
    Read,
    End,
}

/// The program on the layer: does what comes at each turn, and tells each read's answer, or
/// `refused` where the layer takes no read.
struct Program {
    commands: Receiver<Vec<Do>>,
    opened: Option<Sender<Waker>>,
    answers: Sender<Answer>,
    keys: Sender<()>,
    sizes: Sender<[u32; 2]>,
    turns: Arc<AtomicUsize>,
}

#[derive(Debug, PartialEq)]
enum Answer {
    Text(String),
    Nothing,
    Refused,
}

impl Handler for Program {
    fn opened(&mut self, layer: &mut Layer<'_>, _: WindowId, _: Drawn) -> Result<(), Stopped> {
        let opened = self.opened.take().expect("one window");
        opened.send(layer.waker()).expect("the test");
        Ok(())
    }

    fn turn(&mut self, layer: &mut Layer<'_>, happened: Happened) -> Control {
        self.turns.fetch_add(1, Ordering::SeqCst);
        for (_, _, input) in happened.inputs {
            if matches!(input, Input::Key(_) | Input::PointerButton { .. }) {
                let _ = self.keys.send(());
            }
        }
        for (_, window) in happened.windows {
            if let Some(drawn) = window.drawn {
                let _ = self.sizes.send(drawn.pixels);
            }
        }
        for (_, text) in happened.clipboard {
            let _ = self
                .answers
                .send(text.map_or(Answer::Nothing, Answer::Text));
        }
        let mut control = Control::Wait(None);
        for each in self.commands.try_iter().flatten() {
            match each {
                Do::Copy(text) => layer.write_clipboard(text),
                Do::Read => {
                    if layer.read_clipboard().is_none() {
                        let _ = self.answers.send(Answer::Refused);
                    }
                }
                Do::End => control = Control::Exit,
            }
        }
        control
    }

    fn closing(&mut self, _: WindowId) {}

    fn session_ends(&mut self) -> i32 {
        0
    }
}

/// The program running on a thread of its own.
struct Running {
    commands: Sender<Vec<Do>>,
    waker: Waker,
    answers: Receiver<Answer>,
    /// The keys and the buttons that the program read, down or up.
    keys: Receiver<()>,
    /// Each size that its window was told.
    sizes: Receiver<[u32; 2]>,
    turns: Arc<AtomicUsize>,
    ran: Option<JoinHandle<()>>,
}

impl Running {
    fn start() -> Self {
        LazyLock::force(&STAYS);
        let (commands, taken) = mpsc::channel();
        let (opened, waker) = mpsc::channel();
        let (answered, answers) = mpsc::channel();
        let (typed, keys) = mpsc::channel();
        let (sized, sizes) = mpsc::channel();
        let turns = Arc::new(AtomicUsize::new(0));
        let program = Program {
            commands: taken,
            opened: Some(opened),
            answers: answered,
            keys: typed,
            sizes: sized,
            turns: Arc::clone(&turns),
        };
        let ran = std::thread::spawn(|| {
            let opening = uwui_windowing::Opening {
                title: "clipboard test".to_owned(),
                app_id: "dev.uwui.ClipboardTest".to_owned(),
                size: [320, 240],
                min_size: None,
                fullscreen: false,
                bar: 0,
            };
            uwui_windowing::run(opening, program).1.expect("the run");
        });
        Self {
            commands,
            waker: waker.recv_timeout(SOON).expect("the window"),
            answers,
            keys,
            sizes,
            turns,
            ran: Some(ran),
        }
    }

    /// Has the program do `what` in one turn.
    fn has(&self, what: Vec<Do>) {
        self.commands.send(what).expect("the program runs");
        self.waker.wake_by_ref();
    }

    fn copies(&self, text: &str) {
        self.has(vec![Do::Copy(text.to_owned())]);
    }

    /// The person types a key in the program's window, which it reads.
    fn typed_into(&self) {
        // Down, then up.
        self.given(&["key", "a"], 2);
    }

    /// The person does `input` over the program's window, which reads its `events`.
    fn given(&self, input: &[&str], events: usize) {
        xdotool(&["mousemove", "160", "120"]);
        std::thread::sleep(Duration::from_millis(50));
        while self.keys.try_recv().is_ok() {}
        xdotool(input);
        for _ in 0..events {
            self.keys.recv_timeout(SOON).expect("the input");
        }
    }

    /// The next answer, within `limit`.
    fn answer(&self, limit: Duration) -> Answer {
        self.answers
            .recv_timeout(limit)
            .expect("the read is answered")
    }

    /// What a read gives while `peer` does what `serves` says of each request.
    fn reads(&self, peer: &Peer, serves: impl FnMut(&Peer, &SelectionRequestEvent)) -> Answer {
        self.has(vec![Do::Read]);
        self.answered(peer, serves)
    }

    fn answered(
        &self,
        peer: &Peer,
        mut serves: impl FnMut(&Peer, &SelectionRequestEvent),
    ) -> Answer {
        let deadline = Instant::now() + SOON;
        loop {
            if let Ok(answer) = self.answers.try_recv() {
                return answer;
            }
            assert!(Instant::now() < deadline, "the read is not answered");
            if let Some(request) = peer.next(Duration::from_millis(5), |event| match event {
                Event::SelectionRequest(request) => Some(*request),
                _ => None,
            }) {
                serves(peer, &request);
            }
        }
    }

    /// How long the program takes to end, once asked in the turn that does `what`.
    fn ends(mut self, what: Option<Do>) -> Duration {
        let asked = Instant::now();
        self.has(what.into_iter().chain([Do::End]).collect());
        self.ran.take().expect("it runs").join().expect("the run");
        asked.elapsed()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(ran) = self.ran.take() {
            let _ = self.commands.send(vec![Do::End]);
            self.waker.wake_by_ref();
            let _ = ran.join();
        }
    }
}

fn xdotool(arguments: &[&str]) {
    let ran = std::process::Command::new("xdotool")
        .args(arguments)
        .status()
        .expect("xdotool runs");
    assert!(ran.success(), "xdotool {arguments:?}: {ran}");
}

/// Another client of the server's, with a window that never shows.
struct Peer {
    connection: RustConnection,
    window: u32,
    /// The events read and not yet asked for.
    events: RefCell<VecDeque<Event>>,
}

impl Peer {
    fn new() -> Self {
        let (connection, screen) = x11rb::connect(None).expect("the X server");
        let root = connection.setup().roots[screen].root;
        let peer = Self {
            connection,
            window: 0,
            events: RefCell::default(),
        };
        let window = peer.make_window(root);
        Self { window, ..peer }
    }

    fn make_window(&self, root: u32) -> u32 {
        let window = self.connection.generate_id().expect("an id");
        self.connection
            .create_window(
                0,
                window,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                x11rb::COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )
            .expect("the server")
            .check()
            .expect("the peer's window");
        window
    }

    fn atom(&self, name: &str) -> u32 {
        self.connection
            .intern_atom(false, name.as_bytes())
            .expect("the server")
            .reply()
            .expect("an atom")
            .atom
    }

    /// The first event that `wanted` takes, within `limit`; the others kept.
    fn next<T>(&self, limit: Duration, wanted: impl Fn(&Event) -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + limit;
        loop {
            while let Some(event) = self.connection.poll_for_event().expect("the server") {
                self.events.borrow_mut().push_back(event);
            }
            let mut events = self.events.borrow_mut();
            if let Some((at, found)) = events
                .iter()
                .enumerate()
                .find_map(|(at, event)| Some((at, wanted(event)?)))
            {
                events.remove(at);
                return Some(found);
            }
            drop(events);
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The program's window, found by its class.
    fn program_window(&self) -> u32 {
        let root = self.connection.setup().roots[0].root;
        let tree = self.connection.query_tree(root).expect("the server");
        let children = tree.reply().expect("the server").children;
        children
            .into_iter()
            .find(|&child| {
                let class = self.value(child, AtomEnum::WM_CLASS.into(), false).2;
                String::from_utf8_lossy(&class).contains("ClipboardTest")
            })
            .expect("the program's window")
    }

    /// The server's time now.
    fn time(&self) -> u32 {
        let property = self.atom("_TEST_TIME");
        self.connection
            .change_property8(
                PropMode::APPEND,
                self.window,
                property,
                AtomEnum::STRING,
                &[],
            )
            .expect("the server")
            .check()
            .expect("the server");
        self.next(SOON, |event| match event {
            Event::PropertyNotify(told) if told.atom == property => Some(told.time),
            _ => None,
        })
        .expect("the server's time")
    }

    fn owner(&self, selection: &str) -> u32 {
        self.connection
            .get_selection_owner(self.atom(selection))
            .expect("the server")
            .reply()
            .expect("the server")
            .owner
    }

    /// Waits for the program to own the clipboard, or not to.
    fn sees_owner(&self, wanted: impl Fn(u32) -> bool) -> bool {
        let deadline = Instant::now() + SOON;
        while !wanted(self.owner("CLIPBOARD")) {
            if Instant::now() > deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }

    /// Takes the selection named `selection` now, as a program whose window the person just used.
    fn takes(&self, selection: &str) -> u32 {
        let time = self.time();
        self.takes_at(selection, time);
        time
    }

    fn takes_at(&self, selection: &str, time: u32) {
        self.connection
            .set_selection_owner(self.window, self.atom(selection), time)
            .expect("the server")
            .check()
            .expect("the server");
        assert_eq!(self.owner(selection), self.window);
    }

    /// Asks `selection` for `target` on `property` at `time`: the property told, zero if refused.
    fn asks(&self, target: u32, property: u32, time: u32) -> u32 {
        self.connection
            .convert_selection(self.window, self.atom("CLIPBOARD"), target, property, time)
            .expect("the server")
            .check()
            .expect("the server");
        self.next(SOON, |event| match event {
            Event::SelectionNotify(told) if told.target == target => {
                assert_eq!(told.time, time, "the request's own time is told back");
                Some(told.property)
            }
            _ => None,
        })
        .expect("an answer")
    }

    /// `property` of `window`, deleted if `delete`: its type, its format and its bytes.
    fn value(&self, window: u32, property: u32, delete: bool) -> (u32, u8, Vec<u8>) {
        let reply = self
            .connection
            .get_property(delete, window, property, AtomEnum::ANY, 0, u32::MAX / 4)
            .expect("the server")
            .reply()
            .expect("the server");
        (reply.type_, reply.format, reply.value)
    }

    /// The clipboard as `target`: its type and its bytes, its pieces put together; none if refused.
    fn pastes(&self, target: &str) -> Option<(u32, Vec<u8>)> {
        let property = self.atom("_TEST_PASTE");
        let target = self.atom(target);
        if self.asks(target, property, self.time()) == 0 {
            return None;
        }
        let (kind, _, bytes) = self.value(self.window, property, false);
        if kind != self.atom("INCR") {
            self.value(self.window, property, true);
            return Some((kind, bytes));
        }
        let mut whole = Vec::new();
        self.value(self.window, property, true);
        loop {
            let (kind, piece) = self.next_piece(property).expect("the next piece");
            assert!(piece.len() <= PIECE, "a piece of {} bytes", piece.len());
            if piece.is_empty() {
                return Some((kind, whole));
            }
            whole.extend(piece);
        }
    }

    /// The next piece written on `property`, taken.
    fn next_piece(&self, property: u32) -> Option<(u32, Vec<u8>)> {
        let deadline = Instant::now() + SOON;
        while Instant::now() < deadline {
            self.next(SOON, |event| match event {
                Event::PropertyNotify(told)
                    if told.atom == property && told.state == Property::NEW_VALUE =>
                {
                    Some(())
                }
                _ => None,
            })?;
            let (kind, _, piece) = self.value(self.window, property, true);
            if kind != 0 {
                return Some((kind, piece));
            }
        }
        None
    }

    /// Answers `request`, its property written before if `given`.
    fn tells(&self, request: &SelectionRequestEvent, given: bool) {
        let told = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: if given { request.property } else { 0 },
        };
        self.connection
            .send_event(false, request.requestor, EventMask::NO_EVENT, told)
            .expect("the server")
            .check()
            .expect("the server");
    }

    /// Gives `bytes` of type `kind` on one property.
    fn gives(&self, request: &SelectionRequestEvent, kind: u32, bytes: &[u8]) {
        self.connection
            .change_property8(
                PropMode::REPLACE,
                request.requestor,
                request.property,
                kind,
                bytes,
            )
            .expect("the server")
            .check()
            .expect("the server");
        self.tells(request, true);
    }

    /// Gives `pieces` of type `kind` one by one, each once the one before was taken, until the
    /// reader's window goes.
    fn gives_pieces<'a>(
        &self,
        request: &SelectionRequestEvent,
        kind: u32,
        pieces: impl Iterator<Item = &'a [u8]>,
    ) {
        use x11rb::protocol::xproto::ChangeWindowAttributesAux;
        self.connection
            .change_window_attributes(
                request.requestor,
                &ChangeWindowAttributesAux::new()
                    .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY),
            )
            .expect("the server")
            .check()
            .expect("the server");
        self.connection
            .change_property32(
                PropMode::REPLACE,
                request.requestor,
                request.property,
                self.atom("INCR"),
                &[1],
            )
            .expect("the server")
            .check()
            .expect("the server");
        self.tells(request, true);
        for piece in pieces {
            let taken = self.next(SOON, |event| match event {
                // Of this read's window alone: the one before may have left its last piece's.
                Event::PropertyNotify(told)
                    if told.window == request.requestor
                        && told.atom == request.property
                        && told.state == Property::DELETE =>
                {
                    Some(true)
                }
                Event::DestroyNotify(gone) if gone.window == request.requestor => Some(false),
                _ => None,
            });
            if !taken.expect("the piece before was not taken") {
                return;
            }
            // Refused if the reader left meanwhile.
            if self
                .connection
                .change_property8(
                    PropMode::REPLACE,
                    request.requestor,
                    request.property,
                    kind,
                    piece,
                )
                .expect("the server")
                .check()
                .is_err()
            {
                return;
            }
        }
    }
}

/// `length` bytes of a text whose pieces all differ, a character of three bytes among them.
fn long(length: usize) -> String {
    let mut text = String::with_capacity(length);
    for at in 0_usize.. {
        let line = format!("{at} €\n");
        if text.len() + line.len() > length {
            break;
        }
        text.push_str(&line);
    }
    text.extend(std::iter::repeat_n('.', length - text.len()));
    text
}

#[test]
fn a_copy_is_given_in_each_form_by_the_conventions() {
    let program = Running::start();
    let peer = Peer::new();
    // Before any input of the person's, no time to name: nothing is copied.
    program.copies("too early");
    program.has(vec![Do::Read]);
    assert_eq!(program.answer(SOON), Answer::Nothing);
    assert_eq!(peer.owner("CLIPBOARD"), 0);

    program.typed_into();
    let before = peer.time();
    // Several after one press: the last counts.
    for text in ["first", "second", "où €\n"] {
        program.copies(text);
    }
    assert!(peer.sees_owner(|owner| owner != 0), "nothing was copied");
    std::thread::sleep(Duration::from_millis(300));
    let turns = program.turns.load(Ordering::SeqCst);

    let atom = |name: &str| peer.atom(name);
    let numbers = |bytes: &[u8]| -> Vec<u32> {
        let (numbers, _) = bytes.as_chunks::<4>();
        numbers
            .iter()
            .map(|each| u32::from_ne_bytes(*each))
            .collect()
    };
    let utf8 = "où €\n".as_bytes().to_vec();
    for (name, kind, bytes) in [
        ("UTF8_STRING", "UTF8_STRING", utf8.clone()),
        (
            "text/plain;charset=utf-8",
            "text/plain;charset=utf-8",
            utf8.clone(),
        ),
        ("text/plain", "text/plain", utf8.clone()),
        ("TEXT", "UTF8_STRING", utf8.clone()),
        ("STRING", "STRING", b"o\xf9 ?\n".to_vec()),
        ("SAVE_TARGETS", "NULL", Vec::new()),
    ] {
        assert_eq!(peer.pastes(name), Some((atom(kind), bytes)), "{name}");
    }
    let (kind, targets) = peer.pastes("TARGETS").expect("the targets");
    assert_eq!(kind, u32::from(AtomEnum::ATOM));
    let mut told = numbers(&targets);
    let mut wanted: Vec<u32> = [
        "TARGETS",
        "TIMESTAMP",
        "MULTIPLE",
        "SAVE_TARGETS",
        "UTF8_STRING",
        "text/plain;charset=utf-8",
        "text/plain",
        "STRING",
        "TEXT",
    ]
    .map(atom)
    .to_vec();
    told.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(told, wanted);
    let (kind, acquired) = peer.pastes("TIMESTAMP").expect("the time");
    assert_eq!(kind, u32::from(AtomEnum::INTEGER));
    let acquired = numbers(&acquired)[0];
    assert!(
        acquired != 0 && acquired <= before,
        "the copy names {acquired}, not the key's time, before {before}"
    );
    assert_eq!(peer.pastes("image/png"), None);

    // From before the copy: another program's then.
    let (text, on) = (atom("UTF8_STRING"), atom("_TEST_PASTE"));
    assert_eq!(peer.asks(text, on, acquired - 1), 0);
    assert_eq!(peer.asks(text, on, acquired), on);
    assert_eq!(peer.asks(text, on, x11rb::CURRENT_TIME), on);
    // An old program names no property: its target's.
    assert_eq!(peer.asks(text, x11rb::NONE, peer.time()), text);
    assert_eq!(peer.value(peer.window, text, true).2, utf8);

    // Several at once, one of them impossible.
    let (one, two) = (atom("_TEST_ONE"), atom("_TEST_TWO"));
    let pairs = [text, one, atom("image/png"), two];
    peer.connection
        .change_property32(
            PropMode::REPLACE,
            peer.window,
            on,
            atom("ATOM_PAIR"),
            &pairs,
        )
        .expect("the server")
        .check()
        .expect("the server");
    assert_eq!(peer.asks(atom("MULTIPLE"), on, peer.time()), on);
    assert_eq!(peer.value(peer.window, one, true).2, utf8);
    assert_eq!(peer.value(peer.window, two, true).0, 0);
    let answered = numbers(&peer.value(peer.window, on, true).2);
    assert_eq!(answered, [text, one, 0, two]);
    assert_eq!(peer.asks(atom("MULTIPLE"), x11rb::NONE, peer.time()), 0);

    assert_eq!(
        program.turns.load(Ordering::SeqCst),
        turns,
        "the programs that read turned the host"
    );
    // The program's own, copied and read in one turn.
    program.has(vec![Do::Copy("both".to_owned()), Do::Read]);
    assert_eq!(program.answer(SOON), Answer::Text("both".to_owned()));
}

#[test]
fn a_text_longer_than_the_largest_request_goes_both_ways() {
    let program = Running::start();
    let peer = Peer::new();
    program.typed_into();
    let largest = peer.connection.maximum_request_bytes();
    let text = long(largest + 1_000_000);
    program.copies(&text);
    assert!(peer.sees_owner(|owner| owner != 0));
    let start = Instant::now();
    let (kind, bytes) = peer.pastes("UTF8_STRING").expect("the text");
    eprintln!("given: {} bytes in {:?}", bytes.len(), start.elapsed());
    assert_eq!(kind, peer.atom("UTF8_STRING"));
    assert!(bytes == text.as_bytes(), "{} bytes given", bytes.len());

    // The most that is read, longer than a request too.
    assert!(MOST_READ > largest, "the server takes {largest} bytes");
    let text = long(MOST_READ);
    let utf8 = peer.atom("UTF8_STRING");
    peer.takes("CLIPBOARD");
    let start = Instant::now();
    let read = program.reads(&peer, |peer, request| {
        let pieces = text.as_bytes().chunks(1_000_001).chain([&[][..]]);
        peer.gives_pieces(request, utf8, pieces);
    });
    eprintln!("read: {} bytes in {:?}", text.len(), start.elapsed());
    assert!(read == Answer::Text(text), "the text read differs");
    // On one property, as a program without pieces gives it.
    let text = long(3_000_000);
    let read = program.reads(&peer, |peer, request| {
        peer.gives(request, utf8, text.as_bytes());
    });
    assert!(read == Answer::Text(text), "the text read differs");
    // Past the most, in pieces without end.
    let piece = vec![b'a'; 1_000_000];
    let read = program.reads(&peer, |peer, request| {
        peer.gives_pieces(request, utf8, std::iter::repeat_n(&piece[..], 20));
    });
    assert_eq!(read, Answer::Nothing);

    // The program's own.
    program.typed_into();
    let text = long(MOST_READ);
    let start = Instant::now();
    let turns = program.turns.load(Ordering::SeqCst);
    program.has(vec![Do::Copy(text.clone()), Do::Read]);
    let read = program.answer(SOON);
    eprintln!("its own: {} bytes in {:?}", text.len(), start.elapsed());
    assert!(read == Answer::Text(text), "its own text differs");
    // The host had its turn each megabyte.
    let turns = program.turns.load(Ordering::SeqCst) - turns;
    assert!(turns >= MOST_READ >> 20, "{turns} turns meanwhile");
}

#[test]
fn a_button_down_or_up_lets_the_program_copy() {
    let program = Running::start();
    let peer = Peer::new();
    for button in ["mousedown", "mouseup"] {
        let before = peer.time();
        program.given(&[button, "1"], 1);
        program.has(vec![Do::Copy(button.to_owned()), Do::Read]);
        assert_eq!(program.answer(SOON), Answer::Text(button.to_owned()));
        let (_, time) = peer.pastes("TIMESTAMP").expect("the copy's time");
        let time = u32::from_ne_bytes(time.try_into().expect("one number"));
        assert!(time >= before, "{button}: an older time");
    }
}

#[test]
fn a_request_between_two_copies_is_given_and_a_reader_too_many_refused() {
    let program = Running::start();
    let peer = Peer::new();
    program.typed_into();
    program.copies("before");
    assert!(peer.sees_owner(|owner| owner != 0));
    let between = peer.time();
    std::thread::sleep(Duration::from_millis(10));
    program.typed_into();
    let text = long(1_000_000);
    program.has(vec![Do::Copy(text.clone()), Do::Read]);
    assert!(program.answer(SOON) == Answer::Text(text.clone()));
    let utf8 = peer.atom("UTF8_STRING");
    let on: Vec<u32> = (0..17)
        .map(|at| peer.atom(&format!("_TEST_READER_{at}")))
        .collect();
    let given = |on: u32| peer.asks(utf8, on, between) == on;
    assert!(on[..16].iter().all(|&on| given(on)));
    assert!(!given(on[16]), "a seventeenth");
    // One that asks again on its property takes its own place, and reads from the start.
    peer.value(peer.window, on[0], true);
    let first = peer.next_piece(on[0]).expect("the first piece").1;
    assert!(given(on[0]));
    // The second piece of the text given up may be told still: what counts is what follows `INCR`.
    std::thread::sleep(Duration::from_millis(50));
    while peer
        .next(Duration::ZERO, |event| {
            matches!(event, Event::PropertyNotify(told) if told.atom == on[0]).then_some(())
        })
        .is_some()
    {}
    let (kind, _, _) = peer.value(peer.window, on[0], true);
    assert_eq!(kind, peer.atom("INCR"));
    assert!(peer.next_piece(on[0]).expect("the first piece").1 == first);
}

#[test]
fn another_program_that_names_the_hosts_window_takes_none_of_its_events() {
    let program = Running::start();
    let peer = Peer::new();
    let window = peer.program_window();
    peer.connection
        .set_selection_owner(window, peer.atom("CLIPBOARD"), peer.time())
        .expect("the server")
        .check()
        .expect("the server");
    assert_eq!(peer.owner("CLIPBOARD"), window);
    program.has(vec![Do::Read]);
    // Asked, which nobody answers.
    std::thread::sleep(Duration::from_millis(200));
    while program.sizes.try_recv().is_ok() {}
    peer.connection
        .configure_window(window, &ConfigureWindowAux::new().width(500))
        .expect("the server")
        .check()
        .expect("the server");
    assert_eq!(program.sizes.recv_timeout(SOON), Ok([500, 240]));
}

#[test]
fn a_text_is_read_from_programs_of_every_kind() {
    let program = Running::start();
    let peer = Peer::new();
    let (utf8, latin1) = (peer.atom("UTF8_STRING"), u32::from(AtomEnum::STRING));
    // No one holds it.
    program.has(vec![Do::Read]);
    assert_eq!(program.answer(SOON), Answer::Nothing);

    let since = peer.takes("CLIPBOARD");
    let read = program.reads(&peer, |peer, request| {
        // The program had no input at all, and the owner refuses a request from before its copy.
        assert!(request.time >= since, "asked at {}", request.time);
        peer.gives(request, utf8, "a\r\nb\0".as_bytes());
    });
    assert_eq!(read, Answer::Text("a\nb".to_owned()));
    // An old program, which knows Latin-1 alone.
    let mut asked = Vec::new();
    let read = program.reads(&peer, |peer, request| {
        asked.push(request.target);
        if request.target == latin1 {
            peer.gives(request, latin1, b"o\xf9");
        } else {
            peer.tells(request, false);
        }
    });
    assert_eq!(read, Answer::Text("où".to_owned()));
    assert_eq!(asked[0], utf8, "the surest name first");
    // One that writes UTF-8 whatever it is asked, as `STRING`.
    let read = program.reads(&peer, |peer, request| {
        peer.gives(request, latin1, "où".as_bytes());
    });
    assert_eq!(read, Answer::Text("où".to_owned()));
    // One that holds an image alone; one that answers with something else; an empty text.
    let read = program.reads(&peer, |peer, request| peer.tells(request, false));
    assert_eq!(read, Answer::Nothing);
    let read = program.reads(&peer, |peer, request| {
        peer.gives(request, AtomEnum::PIXMAP.into(), b"abcd");
    });
    assert_eq!(read, Answer::Nothing);
    let read = program.reads(&peer, |peer, request| peer.gives(request, utf8, b""));
    assert_eq!(read, Answer::Nothing);
    // One slower in all than the silence allowed, never silent as long.
    program.has(vec![Do::Read]);
    let request = peer
        .next(SOON, |event| match event {
            Event::SelectionRequest(request) => Some(*request),
            _ => None,
        })
        .expect("a request");
    let pieces = [b"one ", b"two ", b"last"].iter().map(|piece| {
        std::thread::sleep(SILENT * 2 / 5);
        &piece[..]
    });
    peer.gives_pieces(&request, utf8, pieces.chain([&[][..]]));
    assert_eq!(
        program.answer(SOON),
        Answer::Text("one two last".to_owned())
    );
}

#[test]
fn a_program_that_leaves_or_says_nothing_holds_nothing() {
    let program = Running::start();
    // One that leaves instead of answering, then one that leaves between two pieces.
    for pieces in [None, Some(["half".as_bytes()])] {
        let peer = Peer::new();
        peer.takes("CLIPBOARD");
        program.has(vec![Do::Read]);
        let request = peer
            .next(SOON, |event| match event {
                Event::SelectionRequest(request) => Some(*request),
                _ => None,
            })
            .expect("a request");
        if let Some(pieces) = pieces {
            peer.gives_pieces(&request, peer.atom("UTF8_STRING"), pieces.into_iter());
        }
        std::thread::sleep(Duration::from_millis(50));
        drop(peer);
        assert_eq!(program.answer(SOON), Answer::Nothing);
    }

    // One that never answers: sixteen reads wait for it, one more is refused at once.
    let peer = Peer::new();
    peer.takes("CLIPBOARD");
    let start = Instant::now();
    program.has((0..17).map(|_| Do::Read).collect());
    assert_eq!(program.answer(SOON), Answer::Refused);
    for _ in 0..16 {
        assert_eq!(program.answer(SILENT + SOON), Answer::Nothing);
    }
    assert!(start.elapsed() >= SILENT, "given up early");
    // What it says afterwards reaches no read, and the next goes well.
    let read = program.reads(&peer, |peer, request| {
        if request.time >= peer.time().saturating_sub(1000) {
            peer.gives(request, peer.atom("UTF8_STRING"), b"late");
        }
    });
    assert_eq!(read, Answer::Text("late".to_owned()));
    let turns = program.turns.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(program.turns.load(Ordering::SeqCst), turns, "not at rest");
}

#[test]
fn a_copy_replaced_goes_and_its_readers_end_well() {
    let program = Running::start();
    let peer = Peer::new();
    program.typed_into();
    let text = long(1_000_000);
    program.copies(&text);
    assert!(peer.sees_owner(|owner| owner != 0));
    // A reader takes the first piece, then the person copies elsewhere: it is given the rest.
    let (utf8, on) = (peer.atom("UTF8_STRING"), peer.atom("_TEST_PASTE"));
    assert_eq!(peer.asks(utf8, on, peer.time()), on);
    peer.value(peer.window, on, true);
    let mut whole = peer.next_piece(on).expect("the first piece").1;
    let watched = || {
        peer.connection
            .get_window_attributes(peer.window)
            .expect("the server")
            .reply()
            .expect("the server")
            .all_event_masks
            .contains(EventMask::STRUCTURE_NOTIFY)
    };
    assert!(watched());
    peer.takes("CLIPBOARD");
    loop {
        let (_, piece) = peer.next_piece(on).expect("the next piece");
        if piece.is_empty() {
            break;
        }
        whole.extend(piece);
    }
    assert!(whole == text.as_bytes(), "{} bytes given", whole.len());
    let deadline = Instant::now() + SOON;
    while watched() {
        assert!(Instant::now() < deadline, "the reader is watched for ever");
        std::thread::sleep(Duration::from_millis(5));
    }
    // A copy from before the other's: refused, and what is read is the other's.
    program.has(vec![Do::Copy("stale".to_owned()), Do::Read]);
    let read = program.answered(&peer, |peer, request| {
        peer.gives(request, peer.atom("UTF8_STRING"), b"the other's");
    });
    assert_eq!(read, Answer::Text("the other's".to_owned()));
    assert_eq!(peer.owner("CLIPBOARD"), peer.window);

    // A reader that leaves between two pieces, then another.
    program.typed_into();
    program.copies(&text);
    assert!(peer.sees_owner(|owner| owner != peer.window));
    let gone = Peer::new();
    assert_eq!(gone.asks(utf8, on, gone.time()), on);
    gone.value(gone.window, on, true);
    assert!(gone.next_piece(on).is_some());
    drop(gone);
    let given = peer.pastes("UTF8_STRING").expect("the text").1;
    assert!(given == text.as_bytes(), "{} bytes given", given.len());
}

#[test]
fn the_run_ends_with_its_copy_handed_over() {
    // No manager: a moment for the programs that read each copy, none for an old one.
    let program = Running::start();
    program.typed_into();
    let took = program.ends(Some(Do::Copy("fresh".to_owned())));
    assert!(took >= Duration::from_millis(200), "ended in {took:?}");
    let program = Running::start();
    program.typed_into();
    program.copies("old");
    std::thread::sleep(Duration::from_millis(500));
    let old = program.ends(None);
    eprintln!("without a manager: {took:?} after a copy, {old:?} long after");

    // A reader in the middle of a long text, copied long before: given the rest, the window gone.
    let reader = Peer::new();
    let program = Running::start();
    program.typed_into();
    let text = long(2_000_000);
    program.copies(&text);
    assert!(reader.sees_owner(|owner| owner != 0));
    std::thread::sleep(Duration::from_millis(300));
    let (utf8, on) = (reader.atom("UTF8_STRING"), reader.atom("_TEST_PASTE"));
    assert_eq!(reader.asks(utf8, on, reader.time()), on);
    reader.value(reader.window, on, true);
    let mut whole = reader.next_piece(on).expect("the first piece").1;
    let window = reader.program_window();
    let ending = std::thread::spawn(|| program.ends(None));
    std::thread::sleep(Duration::from_millis(100));
    loop {
        let (_, piece) = reader.next_piece(on).expect("the next piece");
        if piece.is_empty() {
            break;
        }
        whole.extend(piece);
    }
    let gone = reader
        .connection
        .get_window_attributes(window)
        .expect("the server");
    assert!(gone.reply().is_err(), "the program's window shows still");
    let took = ending.join().expect("the run");
    assert!(whole == text.as_bytes(), "{} bytes given", whole.len());
    assert!(took < Duration::from_secs(1), "ended in {took:?}");

    // A manager that takes a long text over, piece by piece.
    let manager = Peer::new();
    manager.takes("CLIPBOARD_MANAGER");
    let asked = |event: &Event| match event {
        Event::SelectionRequest(request) => Some(*request),
        _ => None,
    };
    let program = Running::start();
    program.typed_into();
    let text = long(2_000_000);
    program.copies(&text);
    assert!(manager.sees_owner(|owner| owner != 0));
    std::thread::sleep(Duration::from_millis(500));
    let ending = std::thread::spawn(|| program.ends(None));
    let request = manager.next(SOON, asked).expect("the hand-over");
    assert_eq!(request.selection, manager.atom("CLIPBOARD_MANAGER"));
    assert_eq!(request.target, manager.atom("SAVE_TARGETS"));
    // The list of what to save is left to the manager.
    assert_eq!(
        manager.value(request.requestor, request.property, false).0,
        0
    );
    let saved = manager.pastes("UTF8_STRING").expect("the text").1;
    // At the request's time, as the desktops' managers take it: the server refuses an older one.
    manager.takes_at("CLIPBOARD", request.time);
    manager.tells(&request, false);
    let took = ending.join().expect("the run");
    eprintln!("with a manager: {took:?}");
    assert!(took < Duration::from_secs(1), "ended in {took:?}");
    assert!(saved == text.as_bytes(), "{} bytes saved", saved.len());
    assert_eq!(manager.owner("CLIPBOARD"), manager.window);

    // A copy that another program replaced is not handed over.
    let program = Running::start();
    program.typed_into();
    program.copies("replaced");
    assert!(manager.sees_owner(|owner| owner != manager.window));
    manager.takes("CLIPBOARD");
    std::thread::sleep(Duration::from_millis(100));
    program.ends(None);
    assert!(manager.next(Duration::ZERO, asked).is_none(), "handed over");

    // A manager that never answers.
    let program = Running::start();
    program.typed_into();
    let took = program.ends(Some(Do::Copy("last".to_owned())));
    eprintln!("with a silent manager: {took:?}");
    assert!(
        (Duration::from_secs(1)..SOON).contains(&took),
        "ended in {took:?}"
    );
}
