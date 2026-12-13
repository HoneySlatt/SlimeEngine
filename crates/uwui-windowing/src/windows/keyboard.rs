//! The keyboard's calls of Win32, which feed the translation of its messages (`crate::win32_keys`,
//! `docs/adr/0318-windows-keys-from-their-messages-altgr-neither-control-nor-alt-touch-and-the-pen-through-pointer-messages.md`):
//! the keyboard's next message, left in the queue; Windows' state of the modifier keys, as the
//! thread's messages have it; a virtual key's scan code; a layout's table, asked of `ToUnicodeEx`
//! with its flag that changes nothing of the system's state of the keyboard, whose dead key the
//! whole desktop shares, as ADR-0318 reads Windows, not checked.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, HKL, MAPVK_VK_TO_VSC, MAPVK_VK_TO_VSC_EX, MapVirtualKeyExW,
    ToUnicodeEx, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MSG, PM_NOREMOVE, PM_NOYIELD, PeekMessageW, WM_KEYFIRST, WM_KEYLAST,
};

use crate::win32_keys::{KeyState, Keystroke, Layout, Produced};

/// `ToUnicodeEx`'s flag that leaves the system's state of the keyboard as it is, a dead key
/// included: Windows 10, version 1607, and later, which the layer needs already.
const KEEPS_THE_STATE: u32 = 4;

/// Windows' state of the modifier keys, each side's, and of Caps Lock, as the calling thread's
/// messages have it: the key message handled included.
pub(super) fn key_state() -> KeyState {
    // SAFETY: a read of the calling thread's state of a key, which takes any virtual key; down
    // where its high bit is set.
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key)) } < 0;
    // SAFETY: as above; toggled where its low bit is.
    let caps_lock = unsafe { GetKeyState(i32::from(VK_CAPITAL)) } & 1 != 0;
    KeyState {
        shift: [down(VK_LSHIFT), down(VK_RSHIFT)],
        control: [down(VK_LCONTROL), down(VK_RCONTROL)],
        alt: [down(VK_LMENU), down(VK_RMENU)],
        win: [down(VK_LWIN), down(VK_RWIN)],
        caps_lock,
    }
}

/// The keyboard's next message for `window`, left in its queue: the characters that
/// `TranslateMessage` put behind a press come first, as posted messages do before the input.
/// The call runs the messages that other threads sent meanwhile, the window's procedure among
/// them: the caller holds no borrow of the window's state across it.
pub(super) fn next(window: HWND) -> Option<Keystroke> {
    let mut message = MSG::default();
    // SAFETY: a live message, which the call fills, of the live window.
    let found = unsafe {
        PeekMessageW(
            &raw mut message,
            window,
            WM_KEYFIRST,
            WM_KEYLAST,
            PM_NOREMOVE | PM_NOYIELD,
        )
    } != 0;
    found.then_some(Keystroke {
        message: message.message,
        wparam: message.wParam as u32,
        lparam: message.lParam as u32,
        time: message.time,
    })
}

/// The layout that the calling thread types with.
pub(super) fn current() -> HKL {
    // SAFETY: a read of the calling thread's layout.
    unsafe { GetKeyboardLayout(0) }
}

/// The scan code of the virtual key `vk` on the calling thread's layout, its prefix in the high
/// byte; zero where it has none.
pub(super) fn scan_of(vk: u32) -> u32 {
    // SAFETY: a translation of a number on the thread's layout, which takes any.
    unsafe { MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC_EX, current()) }
}

/// The table of `layout`: what each virtual key gives with Shift, AltGr and Caps Lock, each held
/// or not, Control alone never.
pub(super) fn table(layout: HKL) -> Layout {
    let mut keyboard = [0_u8; 256];
    let mut scan = (None, 0);
    Layout::new(|vk, level| {
        if scan.0 != Some(vk) {
            // SAFETY: a translation of a number on the layout given, which takes any.
            scan = (Some(vk), unsafe {
                MapVirtualKeyExW(u32::from(vk), MAPVK_VK_TO_VSC, layout)
            });
        }
        keyboard.fill(0);
        let held: [(bool, &[VIRTUAL_KEY]); 2] = [
            (level.shift, &[VK_SHIFT, VK_LSHIFT]),
            (level.altgr, &[VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU]),
        ];
        for key in held
            .iter()
            .filter(|(on, _)| *on)
            .flat_map(|(_, keys)| *keys)
        {
            keyboard[usize::from(*key)] = 0x80;
        }
        if level.caps_lock {
            keyboard[usize::from(VK_CAPITAL)] = 0x01;
        }
        let mut buffer = [0_u16; 8];
        // SAFETY: the state of the 256 keys and the buffer, of the length given, live during the
        // call, which reads the one and writes no more than the other; the layout is the
        // thread's, or one that the caller loaded and keeps.
        let written = unsafe {
            ToUnicodeEx(
                u32::from(vk),
                scan.1,
                keyboard.as_ptr(),
                buffer.as_mut_ptr(),
                buffer.len() as i32,
                KEEPS_THE_STATE,
                layout,
            )
        };
        Produced::translated(written, &buffer)
    })
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        self as input, GetKeyboardLayoutList, KLF_NOTELLSHELL, LoadKeyboardLayoutW,
        MAPVK_VSC_TO_VK, UnloadKeyboardLayout,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging as messaging;

    use super::*;
    use crate::win32_keys::{self as keys, Level};

    #[test]
    fn the_translations_numbers_are_win32s() {
        for (ours, win32) in [
            (keys::WM_KEYDOWN, messaging::WM_KEYDOWN),
            (keys::WM_KEYUP, messaging::WM_KEYUP),
            (keys::WM_CHAR, messaging::WM_CHAR),
            (keys::WM_DEADCHAR, messaging::WM_DEADCHAR),
            (keys::WM_SYSKEYDOWN, messaging::WM_SYSKEYDOWN),
            (keys::WM_SYSKEYUP, messaging::WM_SYSKEYUP),
            (keys::WM_SYSCHAR, messaging::WM_SYSCHAR),
            (keys::WM_SYSDEADCHAR, messaging::WM_SYSDEADCHAR),
            (keys::KF_EXTENDED, messaging::KF_EXTENDED << 16),
            (keys::KF_ALTDOWN, messaging::KF_ALTDOWN << 16),
            (keys::KF_REPEAT, messaging::KF_REPEAT << 16),
            (keys::SC_KEYMENU, messaging::SC_KEYMENU),
        ] {
            assert_eq!(ours, win32);
        }
        for (ours, win32) in [
            (keys::VK_CANCEL, input::VK_CANCEL),
            (keys::VK_BACK, input::VK_BACK),
            (keys::VK_TAB, input::VK_TAB),
            (keys::VK_RETURN, input::VK_RETURN),
            (keys::VK_SHIFT, input::VK_SHIFT),
            (keys::VK_CONTROL, input::VK_CONTROL),
            (keys::VK_MENU, input::VK_MENU),
            (keys::VK_PAUSE, input::VK_PAUSE),
            (keys::VK_CAPITAL, input::VK_CAPITAL),
            (keys::VK_ESCAPE, input::VK_ESCAPE),
            (keys::VK_SPACE, input::VK_SPACE),
            (keys::VK_PRIOR, input::VK_PRIOR),
            (keys::VK_NEXT, input::VK_NEXT),
            (keys::VK_END, input::VK_END),
            (keys::VK_HOME, input::VK_HOME),
            (keys::VK_LEFT, input::VK_LEFT),
            (keys::VK_UP, input::VK_UP),
            (keys::VK_RIGHT, input::VK_RIGHT),
            (keys::VK_DOWN, input::VK_DOWN),
            (keys::VK_SNAPSHOT, input::VK_SNAPSHOT),
            (keys::VK_INSERT, input::VK_INSERT),
            (keys::VK_DELETE, input::VK_DELETE),
            (keys::VK_LWIN, input::VK_LWIN),
            (keys::VK_RWIN, input::VK_RWIN),
            (keys::VK_APPS, input::VK_APPS),
            (keys::VK_F1, input::VK_F1),
            (keys::VK_F4, input::VK_F4),
            (keys::VK_F24, input::VK_F24),
            (keys::VK_NUMLOCK, input::VK_NUMLOCK),
            (keys::VK_SCROLL, input::VK_SCROLL),
            (keys::VK_LSHIFT, input::VK_LSHIFT),
            (keys::VK_RSHIFT, input::VK_RSHIFT),
            (keys::VK_LCONTROL, input::VK_LCONTROL),
            (keys::VK_RCONTROL, input::VK_RCONTROL),
            (keys::VK_LMENU, input::VK_LMENU),
            (keys::VK_RMENU, input::VK_RMENU),
            (keys::VK_VOLUME_MUTE, input::VK_VOLUME_MUTE),
            (keys::VK_VOLUME_DOWN, input::VK_VOLUME_DOWN),
            (keys::VK_VOLUME_UP, input::VK_VOLUME_UP),
            (keys::VK_MEDIA_NEXT_TRACK, input::VK_MEDIA_NEXT_TRACK),
            (keys::VK_MEDIA_PREV_TRACK, input::VK_MEDIA_PREV_TRACK),
            (keys::VK_MEDIA_STOP, input::VK_MEDIA_STOP),
            (keys::VK_MEDIA_PLAY_PAUSE, input::VK_MEDIA_PLAY_PAUSE),
            (keys::VK_PACKET, input::VK_PACKET),
        ] {
            assert_eq!(ours, u32::from(win32));
        }
    }

    /// The layouts that the session has loaded.
    fn loaded() -> Vec<HKL> {
        // SAFETY: a count asked with no list.
        let count = unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) };
        let mut list = vec![std::ptr::null_mut(); usize::try_from(count).unwrap_or(0)];
        // SAFETY: a list of the length given, which the call fills.
        let count = unsafe { GetKeyboardLayoutList(count, list.as_mut_ptr()) };
        list.truncate(usize::try_from(count).unwrap_or(0));
        list
    }

    /// A layout that the test loads, by its identifier, without making it the person's; unloaded
    /// as it goes where the session had not loaded it before.
    struct Loaded {
        layout: HKL,
        ours: bool,
    }

    impl Loaded {
        fn new(identifier: &str) -> Self {
            let before = loaded();
            let name = super::super::wide(identifier);
            // SAFETY: a name ended by a null, read during the call; without `KLF_ACTIVATE`, the
            // layout is not made the thread's nor the system's.
            let layout = unsafe { LoadKeyboardLayoutW(name.as_ptr(), KLF_NOTELLSHELL) };
            assert!(!layout.is_null(), "the layout {identifier} did not load");
            let language = u32::from_str_radix(&identifier[4..], 16).expect("a hexadecimal name");
            assert_eq!(
                layout as usize & 0xFFFF,
                language as usize,
                "Windows gave another layout for {identifier}"
            );
            Self {
                layout,
                ours: !before.contains(&layout),
            }
        }
    }

    impl Drop for Loaded {
        fn drop(&mut self) {
            if self.ours {
                // SAFETY: the layout that this test loaded, used no more.
                unsafe { UnloadKeyboardLayout(self.layout) };
            }
        }
    }

    /// The virtual key of the key at the scan code `scan` on `layout`.
    fn key_at(scan: u32, layout: HKL) -> u32 {
        // SAFETY: a translation of a number on a layout loaded.
        unsafe { MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK, layout) }
    }

    #[test]
    fn the_french_layout_has_its_dead_circumflex_and_the_german_its_altgr() {
        let plain = Level::default();
        let shift = Level {
            shift: true,
            ..Level::default()
        };
        let altgr = Level {
            altgr: true,
            ..Level::default()
        };

        let french = Loaded::new("0000040C");
        let typed = table(french.layout);
        // The key right of P, `^` on its own and `¨` with Shift, both dead.
        let circumflex = key_at(0x1A, french.layout);
        assert_eq!(
            typed.produced(circumflex, plain),
            Some(&Produced::Dead('^'))
        );
        assert_eq!(
            typed.produced(circumflex, shift),
            Some(&Produced::Dead('¨'))
        );
        // The key at Q's place types `a` there.
        assert_eq!(
            typed.produced(key_at(0x10, french.layout), plain),
            Some(&Produced::Text("a".to_owned()))
        );

        let german = Loaded::new("00000407");
        let typed = table(german.layout);
        assert!(typed.has_altgr(), "the German layout types with AltGr");
        let q = key_at(0x10, german.layout);
        assert_eq!(
            typed.produced(q, altgr),
            Some(&Produced::Text("@".to_owned()))
        );
        assert_eq!(
            typed.produced(q, plain),
            Some(&Produced::Text("q".to_owned()))
        );

        let english = Loaded::new("00000409");
        assert!(
            !table(english.layout).has_altgr(),
            "the United States' layout types nothing with AltGr"
        );
    }
}
