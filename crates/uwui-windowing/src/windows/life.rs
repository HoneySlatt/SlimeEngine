//! A window's life on Windows beyond its own size and input
//! (`docs/adr/0320-m6d7c3-cut-in-three-a-windows-window-held-while-hidden-its-resume-told-at-once-its-sessions-end-never-held-back.md`):
//! why it holds its signal while hidden, and the system's notices that it registers for.
//!
//! A window holds its signal while one reason at least hides it: minimized, cloaked (on another
//! virtual desktop, or hidden by the shell), its session locked, its session's display off, other
//! windows covering all of it, which the cover's thread computes (`super::cover`). Windows tells
//! the first four apart: `WM_SIZE`; one WinEvent hook of the run's on the cloak's two events of the
//! program's own windows ([`CloakHook`]); `WM_WTSSESSION_CHANGE`; and `PBT_POWERSETTINGCHANGE` of
//! the session's display. Each window is also registered for the suspend's and the resume's
//! notices, which Modern Standby sends only to a window registered so. A registration that fails is
//! logged, its reason then never heard; each window's are undone before it goes, by [`Notices`]'s
//! drop, the hook by its own.

use std::io;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::System::Power::{
    HPOWERNOTIFY, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
    RegisterSuspendResumeNotification, UnregisterPowerSettingNotification,
    UnregisterSuspendResumeNotification,
};
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows_sys::Win32::System::SystemServices::GUID_SESSION_DISPLAY_STATUS;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_WINDOW_HANDLE, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED,
    WINEVENT_OUTOFCONTEXT,
};

/// A reason that hides the window, which then holds its signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hidden {
    Minimized,
    /// On another virtual desktop, or hidden by the shell or by the program.
    Cloaked,
    /// Its session locked.
    Locked,
    /// Its session's display off; a dimmed display still shows it.
    DisplayOff,
    /// Other windows cover all of it (`super::cover`).
    Covered,
}

/// The reasons that hide the window now, a set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Hiding(u8);

impl Hiding {
    /// This set, with `reason` in it or out of it as `hides` says.
    pub(super) fn with(self, reason: Hidden, hides: bool) -> Self {
        let bit = 1 << reason as u8;
        if hides {
            Self(self.0 | bit)
        } else {
            Self(self.0 & !bit)
        }
    }

    /// Whether `reason` hides the window.
    pub(super) fn has(self, reason: Hidden) -> bool {
        self.0 & (1 << reason as u8) != 0
    }

    /// Whether a reason at least hides the window.
    pub(super) fn hides(self) -> bool {
        self.0 != 0
    }

    /// Whether a reason but other windows covering it hides the window: the cover's watch then
    /// rests.
    pub(super) fn hides_but_covered(self) -> bool {
        self.with(Hidden::Covered, false).hides()
    }
}

/// Whether the session's display shows, from a power setting's change that Windows tells: none for
/// another setting's, or a value too short to read.
pub(super) fn display_shown(setting: &POWERBROADCAST_SETTING) -> Option<bool> {
    let setting_guid = setting.PowerSetting;
    let same = setting_guid.data1 == GUID_SESSION_DISPLAY_STATUS.data1
        && setting_guid.data2 == GUID_SESSION_DISPLAY_STATUS.data2
        && setting_guid.data3 == GUID_SESSION_DISPLAY_STATUS.data3
        && setting_guid.data4 == GUID_SESSION_DISPLAY_STATUS.data4;
    if !same || setting.DataLength < 4 {
        return None;
    }
    // SAFETY: Windows gives the setting followed by its `DataLength` bytes, four at least here; the
    // read takes no alignment for granted.
    let value = unsafe {
        std::ptr::addr_of!(setting.Data)
            .cast::<u32>()
            .read_unaligned()
    };
    // 0: off; 1: on; 2: dimmed, which still shows.
    Some(value != 0)
}

/// DWM's attribute `attribute` of `hwnd`, a value of plain data of `T`'s size: none where DWM does
/// not say, as of a window that went.
pub(super) fn dwm_attribute<T: Copy + Default>(hwnd: HWND, attribute: i32) -> Option<T> {
    let mut value = T::default();
    // SAFETY: any window's handle, which DWM checks, and a value of plain data of the size given,
    // which the call fills with any bytes that `T` may hold: the attributes read are integers and
    // rectangles.
    let read = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            attribute as u32,
            (&raw mut value).cast(),
            size_of::<T>() as u32,
        )
    };
    (read == 0).then_some(value)
}

/// Whether `hwnd` is cloaked now: false where Windows does not say.
pub(super) fn cloaked(hwnd: HWND) -> bool {
    dwm_attribute::<u32>(hwnd, DWMWA_CLOAKED).is_some_and(|cloak| cloak != 0)
}

/// The hook of the cloak's events of the program's own windows, undone as it drops.
pub(super) struct CloakHook(HWINEVENTHOOK);

impl CloakHook {
    /// Hooks `cloak_changed` on the cloak's events of the program's own windows, which Windows then
    /// calls on this thread, within its calls that read messages: the cloaks of other programs'
    /// windows wake nothing. A failure is logged, and no cloak is then heard.
    pub(super) fn hook(cloak_changed: WINEVENTPROC) -> Self {
        // SAFETY: a callback of this program, out of context, which Windows calls on this thread,
        // for the windows of this process.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_CLOAKED,
                EVENT_OBJECT_UNCLOAKED,
                std::ptr::null_mut(),
                cloak_changed,
                GetCurrentProcessId(),
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_null() {
            tracing::warn!("the cloak's events are not hooked: a cloaked window holds no frame");
        }
        Self(hook)
    }
}

impl Drop for CloakHook {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the hook that `hook` made on this thread, undone once.
            unsafe { UnhookWinEvent(self.0) };
        }
    }
}

/// A window's registrations for the system's notices, undone as they drop, before the window goes.
pub(super) struct Notices {
    hwnd: HWND,
    suspends: HPOWERNOTIFY,
    display: HPOWERNOTIFY,
    session: bool,
}

impl Notices {
    /// Registers `hwnd` for the suspend's and the resume's notices, its session's lock and its
    /// display's state. Each failure is logged and leaves its notice unheard.
    pub(super) fn register(hwnd: HWND) -> Self {
        // SAFETY: the live window, which receives the notices as `WM_POWERBROADCAST`.
        let suspends =
            unsafe { RegisterSuspendResumeNotification(hwnd, DEVICE_NOTIFY_WINDOW_HANDLE) };
        if suspends == 0 {
            tracing::warn!(
                error = %io::Error::last_os_error(),
                "the suspend's and the resume's notices are not registered: a resume is told at the next turn"
            );
        }
        // SAFETY: as above, with a setting's GUID that Windows defines; Windows tells the display's
        // state at once, then each change.
        let display = unsafe {
            RegisterPowerSettingNotification(
                hwnd,
                &GUID_SESSION_DISPLAY_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
        };
        if display == 0 {
            tracing::warn!(
                error = %io::Error::last_os_error(),
                "the display's state is not registered: a display off holds no frame"
            );
        }
        // SAFETY: the live window, which receives the session's changes as `WM_WTSSESSION_CHANGE`.
        let session = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) } != 0;
        if !session {
            tracing::warn!(
                error = %io::Error::last_os_error(),
                "the session's lock is not registered: a locked session holds no frame"
            );
        }
        Self {
            hwnd,
            suspends,
            display,
            session,
        }
    }
}

impl Drop for Notices {
    fn drop(&mut self) {
        // SAFETY: what `register` made, on the window that still lives, each undone once.
        unsafe {
            if self.session {
                WTSUnRegisterSessionNotification(self.hwnd);
            }
            if self.display != 0 {
                UnregisterPowerSettingNotification(self.display);
            }
            if self.suspends != 0 {
                UnregisterSuspendResumeNotification(self.suspends);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::core::GUID;

    use super::*;

    #[test]
    fn the_window_is_hidden_while_one_reason_at_least_hides_it() {
        let none = Hiding::default();
        assert!(!none.hides());
        let locked = none.with(Hidden::Locked, true);
        assert!(locked.hides());
        // Minimized and shown again while locked: still hidden.
        let both = locked.with(Hidden::Minimized, true);
        assert!(both.has(Hidden::Minimized) && both.has(Hidden::Locked));
        assert!(!both.has(Hidden::Cloaked));
        assert!(both.with(Hidden::Minimized, false).hides());
        // A reason told twice, or told gone when absent, changes nothing.
        assert_eq!(both.with(Hidden::Locked, true), both);
        assert_eq!(locked.with(Hidden::Cloaked, false), locked);
        // Every reason gone: shown.
        let all = [
            Hidden::Minimized,
            Hidden::Cloaked,
            Hidden::Locked,
            Hidden::DisplayOff,
            Hidden::Covered,
        ];
        let hidden = all.iter().fold(none, |set, &reason| set.with(reason, true));
        let shown = all.iter().fold(hidden, |set, &reason| {
            assert!(set.hides());
            set.with(reason, false)
        });
        assert!(!shown.hides());
        // Covered alone, then with another reason.
        let covered = none.with(Hidden::Covered, true);
        assert!(covered.hides() && !covered.hides_but_covered());
        assert!(covered.with(Hidden::Locked, true).hides_but_covered());
    }

    /// A setting's change as Windows lays it out: its GUID, its length, then its bytes.
    #[repr(C)]
    struct Told {
        setting: POWERBROADCAST_SETTING,
        rest: [u8; 4],
    }

    /// Whether the display shows, as `display_shown` reads a change of `guid`, `length` bytes long,
    /// whose value is `value`, written in place.
    fn shown(guid: GUID, length: u32, value: u32) -> Option<bool> {
        let mut told = Told {
            setting: POWERBROADCAST_SETTING {
                PowerSetting: guid,
                DataLength: length,
                Data: [0],
            },
            rest: [0; 4],
        };
        // SAFETY: four bytes from the setting's data on, within the value, which is not moved
        // before it is read.
        unsafe {
            std::ptr::addr_of_mut!(told.setting.Data)
                .cast::<u32>()
                .write_unaligned(value);
        }
        display_shown(&told.setting)
    }

    #[test]
    fn the_sessions_display_shows_unless_it_is_off() {
        let display = GUID_SESSION_DISPLAY_STATUS;
        assert_eq!(shown(display, 4, 0), Some(false));
        assert_eq!(shown(display, 4, 1), Some(true));
        // Dimmed: it still shows.
        assert_eq!(shown(display, 4, 2), Some(true));
        // Too short to read, or another setting's.
        assert_eq!(shown(display, 1, 0), None);
        let other = GUID::from_u128(0x6fe6_9556_704a_47a0_8f24_c28d_936f_da47);
        assert_eq!(shown(other, 4, 0), None);
    }
}
