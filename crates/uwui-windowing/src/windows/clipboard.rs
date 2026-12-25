//! The clipboard on Windows
//! (`docs/adr/0377-the-clipboard-always-read-through-the-system-its-text-carried-within-the-loop.md`).
//!
//! - *A copy* gives Windows the text itself, at once: it outlives the program, and nothing is asked
//!   of the program after. One program at a time opens the clipboard, and a history of copies, or
//!   a remote desktop, opens it at each change: a copy refused is tried again by a timer, a second
//!   at most, the loop turning meanwhile.
//! - *A read* is made on a thread of its own, which ends with it: a program that promised its text
//!   without giving it is asked for it by Windows then, for 30 seconds if it does not answer,
//!   while the read waits.

use std::cell::{Cell, RefCell};
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use uwui_time::Instant;
use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::timer::Poster;
use super::{CLIPBOARD, CLIPBOARD_AGAIN};
use crate::ClipboardRead;
use crate::clipboard::{MOST_READ, text_of_wide, wide_of};
use crate::clock;

/// How long a clipboard that another program keeps open is tried, and how often: a program holds
/// it for some milliseconds.
const TRIED: Duration = Duration::from_secs(1);
const AGAIN: Duration = Duration::from_millis(10);
/// The most reads at once, each a thread; one more is refused.
const MOST_READS: usize = 16;

/// A copy that another program's open clipboard refused, and the reads asked after it.
struct Refused {
    text: Vec<u16>,
    until: Instant,
    reads: Vec<ClipboardRead>,
}

/// The run's clipboard, on the loop's thread, but for its answers.
#[derive(Default)]
pub(super) struct Clipboard {
    refused: RefCell<Option<Refused>>,
    /// The number of the last read, and how many are not answered yet.
    last: Cell<u64>,
    under_way: Cell<usize>,
    /// The answers, which the reads' threads leave before they post [`CLIPBOARD`].
    answers: Answers,
}

type Answers = Arc<Mutex<Vec<(ClipboardRead, Option<String>)>>>;

/// Where a thread posts, as [`super::Run`]'s waker: nowhere once the window of messages goes.
type Wakes = Arc<Mutex<Option<Poster>>>;

impl Clipboard {
    /// Puts `text` on the clipboard, which `owner`, the window of messages, then owns: now, or as
    /// its timer comes.
    pub(super) fn write(&self, owner: HWND, wakes: &Wakes, text: &str) {
        let reads = self
            .refused
            .take()
            .map_or_else(Vec::new, |before| before.reads);
        self.refused.replace(Some(Refused {
            text: wide_of(text),
            until: clock::now() + TRIED,
            reads,
        }));
        self.again(owner, wakes);
    }

    /// Tries the copy that waits, if one does, then starts the reads asked after it.
    pub(super) fn again(&self, owner: HWND, wakes: &Wakes) {
        // Taken out: Windows tells its owner that the clipboard changes within the calls.
        let Some(refused) = self.refused.take() else {
            return;
        };
        if let Err(error) = put(owner, &refused.text) {
            if clock::now() < refused.until {
                let millis = u32::try_from(AGAIN.as_millis()).unwrap_or(u32::MAX);
                // SAFETY: the live window of messages, of this thread, whose procedure takes the
                // timer; its destruction destroys it too.
                if unsafe { SetTimer(owner, CLIPBOARD_AGAIN, millis, None) } != 0 {
                    self.refused.replace(Some(refused));
                    return;
                }
            }
            tracing::warn!(%error, "nothing is copied: the clipboard is held by another program");
        }
        // SAFETY: as above; a timer that does not run is no error that matters.
        unsafe { KillTimer(owner, CLIPBOARD_AGAIN) };
        for read in refused.reads {
            self.start(read, wakes);
        }
    }

    /// Asks a read, after the copy that waits if one does; none past [`MOST_READS`].
    pub(super) fn read(&self, wakes: &Wakes) -> Option<ClipboardRead> {
        if self.under_way.get() >= MOST_READS {
            return None;
        }
        self.under_way.set(self.under_way.get() + 1);
        self.last.set(self.last.get() + 1);
        let read = ClipboardRead(self.last.get());
        if let Some(refused) = &mut *self.refused.borrow_mut() {
            refused.reads.push(read);
        } else {
            self.start(read, wakes);
        }
        Some(read)
    }

    /// Reads for `read` on a thread that ends with it. The thread outlives a run that ends
    /// meanwhile, and then posts nowhere.
    fn start(&self, read: ClipboardRead, wakes: &Wakes) {
        let (answers, posts) = (Arc::clone(&self.answers), Arc::clone(wakes));
        let answer = move |text| {
            answers
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((read, text));
            if let Some(poster) = *posts.lock().unwrap_or_else(PoisonError::into_inner) {
                poster.post(CLIPBOARD, 0, 0);
            }
        };
        let failed = answer.clone();
        let started = std::thread::Builder::new()
            .name("uwui clipboard".to_owned())
            .spawn(move || answer(taken()));
        if let Err(error) = started {
            tracing::warn!(%error, "no thread to read the clipboard");
            failed(None);
        }
    }

    /// The answers since they were last taken.
    pub(super) fn take_answers(&self) -> Vec<(ClipboardRead, Option<String>)> {
        let answers =
            std::mem::take(&mut *self.answers.lock().unwrap_or_else(PoisonError::into_inner));
        self.under_way
            .set(self.under_way.get().saturating_sub(answers.len()));
        answers
    }

    /// Whether a copy waits for another program to close the clipboard.
    pub(super) fn waits(&self) -> bool {
        self.refused.borrow().is_some()
    }

    /// The program ends: tries the copy that waits until its time passes, blocking.
    pub(super) fn end(&self, owner: HWND) {
        while let Some(refused) = self.refused.take() {
            if put(owner, &refused.text).is_err() && clock::now() < refused.until {
                self.refused.replace(Some(refused));
                std::thread::sleep(AGAIN);
            }
        }
    }
}

/// The clipboard opened by this thread, until it is dropped.
struct Opened;

impl Opened {
    /// Opens the clipboard, for `owner` to own what it puts there, or null to read it.
    fn by(owner: HWND) -> io::Result<Self> {
        // SAFETY: a live window of this thread, or null.
        if unsafe { OpenClipboard(owner) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: this thread opened it.
        unsafe { CloseClipboard() };
    }
}

/// Windows' memory that holds `units`, which the clipboard takes; the caller frees it otherwise.
fn memory_of(units: &[u16]) -> io::Result<HGLOBAL> {
    // SAFETY: a call without pointers; the memory is new, or null.
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, size_of_val(units)) };
    if memory.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the memory just made, locked while it is written, of the units' size, aligned for any
    // type as Windows' allocations are.
    unsafe {
        let place = GlobalLock(memory).cast::<u16>();
        if place.is_null() {
            let error = io::Error::last_os_error();
            GlobalFree(memory);
            return Err(error);
        }
        place.copy_from_nonoverlapping(units.as_ptr(), units.len());
        GlobalUnlock(memory);
    }
    Ok(memory)
}

/// Puts `units`, ended by a null, on the clipboard, in place of what it held.
fn put(owner: HWND, units: &[u16]) -> io::Result<()> {
    let _opened = Opened::by(owner)?;
    let memory = memory_of(units)?;
    // SAFETY: the clipboard that this thread holds open, and memory made for it, which it owns once
    // it took it.
    unsafe {
        if EmptyClipboard() == 0 || SetClipboardData(u32::from(CF_UNICODETEXT), memory).is_null() {
            let error = io::Error::last_os_error();
            GlobalFree(memory);
            return Err(error);
        }
    }
    Ok(())
}

/// The clipboard's text, tried while another program keeps it open: none where it holds none, or
/// more than is read.
fn taken() -> Option<String> {
    let until = clock::now() + TRIED;
    let opened = loop {
        match Opened::by(std::ptr::null_mut()) {
            Ok(opened) => break opened,
            Err(error) if clock::now() >= until => {
                tracing::warn!(%error, "nothing is pasted: the clipboard is held by another program");
                return None;
            }
            Err(_) => std::thread::sleep(AGAIN),
        }
    };
    // SAFETY: the clipboard that this thread holds open. The memory stays the clipboard's, live
    // until it is closed, which is after the copy; read within its size, aligned as above.
    let units = unsafe {
        let memory = GetClipboardData(u32::from(CF_UNICODETEXT));
        if memory.is_null() {
            return None;
        }
        let length = GlobalSize(memory) / size_of::<u16>();
        if length > MOST_READ {
            tracing::warn!(length, "nothing is pasted: the text is too long");
            return None;
        }
        let place = GlobalLock(memory).cast::<u16>();
        if place.is_null() {
            return None;
        }
        let units = std::slice::from_raw_parts(place, length).to_vec();
        GlobalUnlock(memory);
        units
    };
    // Closed before the text is made: another program may wait for it.
    drop(opened);
    text_of_wide(&units)
}
