# 0334. Windows' bar in uwui's layout: DWM's frame kept, Windows' caption, the point asked of the host; M6d.7e2c cut in two

- Status: Accepted; supersedes in part
  [0326](0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md)
  (what M6d.7e2c delivers, Windows' layer doing nothing of the frame's requests) and
  [0328](0328-the-frames-shape-decided-by-uwui-four-rounded-corners-a-solid-frame-m6d7e2b-cut-in-two.md)
  (Windows' system drawing its own frame); superseded in part by
  [0339](0339-windows-buttons-codes-on-uwuis-bar-their-messages-told-as-the-windows-input-snap-layouts-checked-on-the-hosted-machine.md)
  (the hit test of the bar's buttons, and how Snap Layouts are checked)
- Date: 2026-12-14

## Context

[ADR-0326](0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md) gave
M6d.7e2c a custom frame on Windows, whose `WM_NCHITTEST` reads the kinds of a point
(`Ui::point_kind`), Snap Layouts on the button of maximizing, and a maximized window's inset.

The facts, read on 2026-12-14 in the repository:

- Windows' layer opens `WS_OVERLAPPEDWINDOW` windows whose caption Windows draws; it tells the
  host that the platform draws the bar, ignores `Opening::bar`, and does nothing of the frame's five
  requests. Its sizes go through `AdjustWindowRectExForDpi`, which counts the caption.
- The layer knows no uwui; the host is lent to the windows' procedures only while the layer's wait
  runs, and a procedure called while the host's own turn runs cannot reach it.
- The blank example opens a window without a bar of uwui's (`Opening::bar` 0), which keeps Windows'
  caption, and is measured against winit's captioned window.
- The Windows virtual machine is out of service: CI's Windows runner (Server 2025, a desktop, input
  through `SendInput` and touch injection) is the only check on Windows.

The field, read on 2026-12-14 in current sources (survey kept outside the repository): Windows
Terminal, Chromium, Zed's gpui, tao and winit keep `WS_CAPTION | WS_THICKFRAME | WS_SYSMENU`, let
`DefWindowProc` compute the frame in `WM_NCCALCSIZE` and take back its top alone: nothing while
restored on Windows 10, the visible border's thickness on Windows 11
(`DWMWA_VISIBLE_FRAME_BORDER_THICKNESS`), the frame's thickness while maximized, and two pixels on
an auto-hidden taskbar's side. DWM keeps the shadow, and on Windows 11 the rounded corners and the
thin border. All leave a drag and a double click on the caption to Windows (`HTCAPTION`); all give
the three buttons Windows' codes, `HTMAXBUTTON` being what Snap Layouts need, and handle their
non-client mouse and pointer messages themselves. Chromium and gpui answer `WM_NCHITTEST`
synchronously from the interface, gpui from the frame last drawn, answering nothing while it is
busy. gpui answers `OBJID_TITLEBAR` with `E_NOINTERFACE`, so that UI Automation shows no hidden
bar of Windows' beside the program's.

A challenge of a first design found: the blank window losing its caption; Win32's modal loops run
from within the host's turn, which would stop every window; a press on Windows' caption that never
reaches uwui's rules of a press, leaving a menu open; touch and the pen on non-client buttons;
the pointer told gone as it crosses to the non-client area; the hit test's order with the borders
kept; a maximized window whose scale changes; Windows 10's top and Windows 11's; a screen reader's
second bar; the frame's solid meaning tied to the surface. The decisions below answer them.

## Decision

**M6d.7e2c cut in two**, the owner's choice of 2026-12-14:

- **M6d.7e2c1 — Windows' frame around uwui's bar**: the caption taken out of Windows' frame, its
  borders and DWM's shadow kept; the caption and the top edge answered from `Ui::point_kind`, moved
  and resized by Windows; uwui's buttons in the client area, as on Wayland, the layer maximizing,
  restoring and minimizing; a maximized window's inset; checked in CI.
- **M6d.7e2c2 — Windows' buttons and Snap Layouts**: the buttons answered `HTMINBUTTON`,
  `HTMAXBUTTON` and `HTCLOSE`, their non-client mouse and pointer messages translated, Snap
  Layouts checked by hand, once the Windows virtual machine is back.

**DWM's frame kept**, the owner's choice: the window keeps its style; Windows draws its shadow, and
on Windows 11 its rounded corners and thin border; uwui's frame draws the bar alone, without margins,
shadow or rounded corners. Windows resizes the window by its own borders on its sides and bottom;
uwui's frame resizes it by its top edge, a band of the window's own pixels.

**Windows' caption**, the owner's choice: `WM_NCHITTEST` answers `HTCAPTION` on the caption, so that
Windows moves the window, snaps it by a drag, maximizes it by a double click at the system's
double-click time, and moves it by touch and the pen; a secondary click shows its system menu.
The press still reaches uwui, which applies its rules of a press outside an open menu and asks
nothing.

**The point asked of the host, synchronously**, the owner's choice: the layer asks the host what a
point of the window's bar is, `Handler::point`, which the desktop host answers from `Ui::point_kind`
on the last layout, a default answering the client area.

The lead's, within them:

- **The frame's flag.** `Configured::platform_frame` and `WindowFrame::platform_frame` say that the
  platform keeps a frame of its own around uwui's bar: no margins whatever the surface, edges along
  the top alone, and a press on the caption or an edge taken and asking nothing, as the platform
  acts on it. Windows' layer sets it on each window whose host draws the bar, `Opening::bar` above
  0; a window without one keeps Windows' caption.
- **`WM_NCCALCSIZE`**: `DefWindowProc` first, then the client's top set to the window's, plus the
  visible border's thickness where DWM tells one (Windows 11), or, maximized, the frame's thickness
  at the window's scale, which overhangs its display; less two pixels on a side whose display holds
  an auto-hidden taskbar, while maximized, which the shell is asked within the message, as Windows
  Terminal does, its edges only where its state tells a taskbar hidden. Filling its display without
  borders, Windows' own.
  The frame changed once the window is made (`SWP_FRAMECHANGED`).
- **`WM_NCHITTEST`**: `DefWindowProc` first, which answers the borders kept; a point that it gives
  the client is the host's within the bar's height from the client's top, the client's below. The
  host's answer: `Region::Caption` is `HTCAPTION`, `Region::Edge` the edge's code; anything else,
  and any point while the host's turn runs or no wait lends it, the client's.
- **A press on the caption or the top edge** (`WM_NCLBUTTONDOWN`, `WM_NCRBUTTONDOWN`) is told to the
  host as the pointer moving there, its button pressed and released, then gone, before
  `DefWindowProc` acts on it.
- **The system menu**: `DefWindowProc` shows none on a caption that Windows does not draw, as
  Windows Terminal's sources say; Windows Terminal and Zed show it themselves. The layer shows it
  where the secondary button went down and up on the caption (`WM_NCRBUTTONUP`), as Chromium does,
  its commands enabled as the window's state allows, which `TrackPopupMenu` does not do itself, and
  posts the command chosen; from within the window's procedure, in the layer's wait, never in the
  host's turn.
- **The sizes**: the bar's height added to the opening size and the smallest size, as on Wayland;
  the frame's sides and bottom from `AdjustWindowRectExForDpi`, its top the restored top; the
  window maximized as Windows says (`IsZoomed`), active as `WM_NCACTIVATE` says, which then goes
  on to `DefWindowProc`, as in Windows Terminal, so that DWM's border follows the activation;
  every request allowed.
- **A scale changed while maximized**: the window is placed over its display's work area, overhung
  by the frame's thickness at the new scale, Windows suggesting the old frame's.
- **The requests**: a maximize, a restore and a minimize posted as the system menu's commands
  (`WM_SYSCOMMAND`), so that Win32 acts on them outside the host's turn; a move, a resize and a menu,
  which uwui's frame asks nothing of on Windows, do nothing.
- **A screen reader**: `OBJID_TITLEBAR` answered `E_NOINTERFACE` on a window whose host draws the
  bar.

## Alternatives considered

Of the owner's:

- **M6d.7e2c whole**: Snap Layouts at once, but a long milestone whose main check waits for the
  virtual machine.
- **uwui's shadow and corners on Windows**, through DirectComposition and a swap chain with alpha:
  the same look as on Wayland, but costlier, without DWM's own shadow and animations, and hard on
  Windows 10.
- **uwui's caption logic on Windows**, the caption in the client area: one logic everywhere, but a
  move started by hand, a double-click time not the system's, and touch's drag lost.
- **A map of the frame's regions given with each image**: always answerable, the presented image's
  regions, and rectangles for UI Automation, but a second description of what `Ui::point_kind`
  decides, which ADR-0326 refused.

Of the lead's:

- **The top edge answered by the layer's own geometry**: a second rule of the edges.
- **The requests served at once within the host's turn** (`SC_MOVE`, `TrackPopupMenu`): Win32's
  modal loops would run where no host is lent, every window stopped until the person lets go.
- **The press on the caption left unseen by uwui**: a menu stays open through a drag.

## Consequences

- `uwui`: `WindowFrame::platform_frame`.
- `uwui-windowing`: `Handler::point`, `Region`, `Configured::platform_frame`; Windows' layer draws no
  caption where the host draws the bar, serves a maximize, a restore and a minimize; `windows-sys`'
  shell feature, for the auto-hidden taskbar.
- `uwui-desktop`: the point answered, the flag told to uwui's frame.
- Debt ([`debt.md`](../debt.md)): Snap Layouts and touch on the buttons (M6d.7e2c2); Windows 10's
  top unchecked; a maximized window's buttons short of the display's corner.

## Validation and reconsideration

- Checked by `uwui`'s frame tests, the layer's unit tests, and `uwui-desktop`'s `windows` tests on
  CI's runner: the bar's caption, edge and buttons, a maximized window within its display.
- Reconsidered if Windows' own frame drawing changes how DWM keeps its shadow without a caption.
