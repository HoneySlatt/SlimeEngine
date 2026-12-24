//! Windows' frame around the bar that the host draws: the hit test's codes of what the host
//! answers, and which of them lie on its bar
//! (`docs/adr/0334-windows-bar-in-uwuis-layout-dwms-frame-kept-windows-caption-the-point-asked-of-the-host-m6d7e2c-cut-in-two.md`).
//!
//! Where the host draws the bar, the window keeps its style, so that Windows keeps its borders on
//! its sides and bottom, DWM its shadow, and Windows 11 its rounded corners and thin border; the
//! window's procedure takes Windows' caption out of the frame (`WM_NCCALCSIZE`), and answers
//! `WM_NCHITTEST` on the bar from what the host tells of each point ([`crate::Handler::point`]).
//! The bar's buttons take Windows' own codes, which Snap Layouts look for on the button of
//! maximizing, though the host draws them and acts on them: the messages that these codes turn
//! into non-client ones come back to the host as its window's input (`super::pointer`,
//! `super::touch`).

use windows_sys::Win32::UI::WindowsAndMessaging::{
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTCLOSE, HTLEFT, HTMAXBUTTON,
    HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
};

use crate::{BarButton, Edge, Region};

/// How far, in physical pixels, a maximized window leaves the side of its display that holds a
/// taskbar hidden until the pointer reaches it, so that the pointer can: Windows Terminal's and
/// Chromium's figure.
pub(super) const AUTOHIDDEN_TASKBAR: i32 = 2;

/// The code of `WM_NCHITTEST` for what the host tells of a point of its bar.
pub(super) fn hit_code(region: Region) -> u32 {
    match region {
        Region::Caption => HTCAPTION,
        Region::Button(button) => match button {
            BarButton::Minimize => HTMINBUTTON,
            BarButton::Maximize => HTMAXBUTTON,
            BarButton::Close => HTCLOSE,
        },
        Region::Edge(edge) => match edge {
            Edge::Top => HTTOP,
            Edge::Bottom => HTBOTTOM,
            Edge::Left => HTLEFT,
            Edge::Right => HTRIGHT,
            Edge::TopLeft => HTTOPLEFT,
            Edge::TopRight => HTTOPRIGHT,
            Edge::BottomLeft => HTBOTTOMLEFT,
            Edge::BottomRight => HTBOTTOMRIGHT,
        },
        Region::Client => HTCLIENT,
    }
}

/// Whether Windows' hit test `code` is a button's of the bar that the host draws.
pub(super) fn on_button(code: u32) -> bool {
    matches!(code, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
}

/// Whether a press of Windows' hit test `code` lies on the host's bar, its caption or its top edge,
/// which the host hears of before Windows acts on it: Windows' own borders lie outside the window.
pub(super) fn on_bar(code: u32) -> bool {
    matches!(code, HTCAPTION | HTTOP | HTTOPLEFT | HTTOPRIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hosts_regions_are_windows_codes_its_buttons_told_from_the_rest() {
        assert_eq!(hit_code(Region::Client), HTCLIENT);
        assert_eq!(hit_code(Region::Caption), HTCAPTION);
        for (button, code) in [
            (BarButton::Minimize, HTMINBUTTON),
            (BarButton::Maximize, HTMAXBUTTON),
            (BarButton::Close, HTCLOSE),
        ] {
            assert_eq!(hit_code(Region::Button(button)), code);
            assert!(on_button(code) && !on_bar(code), "{button:?}");
        }
        assert_eq!(hit_code(Region::Edge(Edge::Top)), HTTOP);
        assert_eq!(hit_code(Region::Edge(Edge::TopLeft)), HTTOPLEFT);
        assert_eq!(hit_code(Region::Edge(Edge::TopRight)), HTTOPRIGHT);
        assert_eq!(hit_code(Region::Edge(Edge::BottomRight)), HTBOTTOMRIGHT);
        for code in [HTCAPTION, HTTOP, HTTOPLEFT, HTTOPRIGHT] {
            assert!(on_bar(code) && !on_button(code), "{code}");
        }
        for code in [
            HTCLIENT,
            HTLEFT,
            HTRIGHT,
            HTBOTTOM,
            HTBOTTOMLEFT,
            HTBOTTOMRIGHT,
        ] {
            assert!(!on_bar(code) && !on_button(code), "{code}");
        }
    }
}
