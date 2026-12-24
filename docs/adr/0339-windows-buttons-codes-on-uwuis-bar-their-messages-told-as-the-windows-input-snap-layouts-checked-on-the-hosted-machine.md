# 0339. Windows' buttons' codes on uwui's bar, their messages told as the window's input; Snap Layouts checked on the hosted machine

- Status: Accepted; supersedes in part
  [0334](0334-windows-bar-in-uwuis-layout-dwms-frame-kept-windows-caption-the-point-asked-of-the-host-m6d7e2c-cut-in-two.md)
  (the hit test of the bar's buttons, and how Snap Layouts are checked) and
  [0318](0318-windows-keys-from-their-messages-altgr-neither-control-nor-alt-touch-and-the-pen-through-pointer-messages.md)
  (the pointer messages outside the client area)
- Date: 2026-12-24

## Context

[ADR-0334](0334-windows-bar-in-uwuis-layout-dwms-frame-kept-windows-caption-the-point-asked-of-the-host-m6d7e2c-cut-in-two.md)
put uwui's bar in Windows' own frame, its buttons in the client area, and left to M6d.7e2c2 the
codes that Windows 11 looks for to show Snap Layouts, the choice of places for a window that opens
below its button of maximizing. It had them checked by hand, in a virtual machine of the owner's.
The owner no longer uses that machine since 2026-12-24: Windows is checked on GitHub's hosted
machines, as macOS is.

The facts, on 2026-12-24:

- Microsoft's documents ask for `HTMAXBUTTON` from `WM_NCHITTEST`. A point so answered lies outside
  the client area: its messages are the non-client ones, the mouse's in the screen's pixels, and
  `DefWindowProc` presses a button of its own there.
- A mouse that goes from a button to the caption leaves nothing for Windows, which tells its leaving
  the client area, or all that lies outside it, by two messages; one may come after the message
  that tells the mouse in the other. While a window holds the capture, all its messages are the
  client area's.
- Chromium and Zed's gpui take the capture at a press on such a button, and answer the message;
  Windows Terminal and Firefox take none, and lose the release that comes outside the window.
  Chromium handles the non-client pointer messages itself; of the others, those that leave touch to
  `DefWindowProc` act on the mouse messages that it makes. Microsoft calls undefined what
  comes of reading a part of a pointer's messages alone.
- The hosted `windows-2025`, a Windows Server 2025, shows Snap Layouts as the pointer rests on such
  a button, where the pointer moves through `SendInput`, not through `SetCursorPos`. They are a window
  of the shell's of class `XamlExplorerHostIslandWindow`, which `FindWindowEx` finds and
  `EnumWindows` passes over. The same machine takes an injected finger and an injected pen. The
  hosted `windows-11-arm`, a Windows 11, starts behind its first-use screen, which covers its
  desktop.

## Decision

**The bar's buttons answer Windows' codes.** `Handler::point` tells them,
`Region::Button(BarButton)`: minimizing is `HTMINBUTTON`, maximizing or restoring `HTMAXBUTTON`,
closing `HTCLOSE`. They stay uwui's, which draws them and asks what they do. The rest of the hit
test stands as ADR-0334 says: the caption and the top edge Windows', anything else the client's.

**What Windows tells there is told as the window's input**, and answered, so that Windows does
nothing of its own:

- *The mouse.* Each non-client message on a button is read as the client area's that says the same,
  through one path, a double click's second press being a press. A press takes the capture, as in
  the client area, so that a drag off the button and its release reach the host.
- *Its leaving.* The layer keeps which of the two the mouse lies in, the client area or the buttons:
  a leaving of the one that it is no longer in tells nothing, and a move on the caption after a
  button tells that it left.
- *Touch and the pen.* `WM_NCPOINTERDOWN`, `WM_NCPOINTERUPDATE` and `WM_NCPOINTERUP` are read for a
  contact that starts on a button, the host's until it lifts, wherever it goes and whatever becomes
  of the bar, and for the pen that hovers one. Elsewhere on the bar they stay Windows', where the
  contact crosses a button too; a pen that hovered the window leaves it there.

**A capture taken by another window** lets the pointer leave, then releases what was held, in the
client area too: the release alone clicked the button held, closing among them. What was dragged
then drops nowhere, where it dropped on what lay under the pointer.

**Snap Layouts are checked in CI**, on the hosted Windows, by uwui-desktop's `windows` test, with an
injected finger and pen on the buttons. Where a shell shows no Snap Layouts, the test says so and
passes, but fails where `UWUI_TEST_EXPECTS_SNAP_LAYOUTS` is set, as CI sets it. A real touch screen
and a real pen stay with the owner.

## Alternatives considered

- **The release read by its hit test, without the capture** (Windows Terminal, Firefox): a button let
  go of outside the window stays drawn pressed.
- **Touch and the pen left to Windows' mouse messages** on the buttons: no code, but a finger would
  be the mouse there and a finger elsewhere, and a pointer's messages read in part.
- **The moves handed to `DefWindowProc` too**, as Windows Terminal and gpui do, which one project
  says that the flyout needs: Snap Layouts show without it.
- **`windows-11-arm` in CI**: a real Windows 11, but its first-use screen to close at each run, and
  one more job.

## Consequences

- `uwui-windowing`: `Region::Button`, `BarButton`. `uwui-desktop`'s test gains `windows-sys`'
  feature of the common controls, which declares the injected pen's device.
- A change of the shell's class, or a hosted image without Snap Layouts, fails CI's test: the
  variable is then taken out of CI until the test finds them again.
- Debt ([`debt.md`](../debt.md)): a finger held on the button of maximizing.

## Validation and reconsideration

- Checked by the layer's unit tests and by the `windows` test. On the hosted machine, by a trial:
  the first of the layouts clicked put the window on the left half of the display.
- Reconsidered if Windows gives programs another way to ask for Snap Layouts, or if a real touch
  screen or pen behaves otherwise than the injected ones.
