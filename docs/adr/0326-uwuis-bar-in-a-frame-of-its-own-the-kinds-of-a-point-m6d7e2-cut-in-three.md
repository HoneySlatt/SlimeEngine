# 0326. uwui's bar in a frame of its own, the kinds of a point; M6d.7e2 cut in three

- Status: Accepted; supersedes in part
  [0324](0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md)
  (what M6d.7e2 delivers),
  [0255](0255-the-clipboard-through-the-outputs-and-the-hosts-questions.md) (the kinds of a point),
  [0249](0249-the-hosts-api-its-items-and-their-table.md) (the rows "Whose point" and "Insets"),
  [0256](0256-each-root-on-its-target-each-target-its-input-the-active-target-m6d5c3-cut-in-two.md)
  and [0264](0264-the-lifecycle-before-each-targets-size-a-lost-surface-made-again-within-a-budget-m6d5e-cut-in-two.md)
  (their rows "Whose point") and
  [0268](0268-each-target-its-size-from-its-host-a-root-fills-it-stacked-roots-take-where-they-act.md)
  (what a root fills); superseded in part by
  [0328](0328-the-frames-shape-decided-by-uwui-four-rounded-corners-a-solid-frame-m6d7e2b-cut-in-two.md)
  (what M6d.7e2b delivers, the edges outside the window), by
  [0334](0334-windows-bar-in-uwuis-layout-dwms-frame-kept-windows-caption-the-point-asked-of-the-host-m6d7e2c-cut-in-two.md)
  (what M6d.7e2c delivers, Windows' layer doing nothing of the frame's requests), by
  [0337](0337-yuna-in-westons-place.md) (the compositors that the series tests uwui's bar in) and by
  [0376](0376-one-bar-for-the-window-and-its-program-the-mark-of-agents-folded-in-it.md) (what the bar holds, and its height)
- Date: 2026-12-13

## Context

[ADR-0324](0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md)
gave M6d.7e2 a bar, its title, buttons and edges drawn by uwui under Weston and Mutter, through
[ADR-0255](0255-the-clipboard-through-the-outputs-and-the-hosts-questions.md)'s kinds of a point,
and Windows' bar given a place in uwui's layout.

The facts, read on 2026-12-13 in the repository:

- `uwui-windowing`'s Wayland layer asked xdg-decoration for the compositor's bar and drew none
  where it was refused or absent; it read a configure's size and fullscreen alone, and made no
  request of a move, a resize, a window's menu, a maximize or a minimize.
- uwui answered `Ui::covers`, whether a point is the interface's, and no kind of region. Every
  root that is no layer filled its target. Its notifications, palette, floating panels and the
  window's root (F6, the palette's place) read the first root of a target.
- The series' headless Weston takes no input; Mutter takes libei's.
- Weston 16, run with `--backend=x11` inside Xvfb, takes XTest's pointer: a Wayland client got
  `wl_pointer`'s enter, motion and button (probed on the Deck).

The field, read on 2026-12-13 in current sources (survey kept outside the repository):

- xdg-shell: `move` and `resize` name the serial of a press, a stale one ignored; `wm_capabilities`
  (version 5) lists what the compositor does; maximized and tiled sides draw no shadow.
- Weston 14 to 16 give xdg_wm_base 5, `wm_capabilities`, no window's menu, and move or resize only
  while a button is held with the press's serial; Mutter 49 and 50 give version 7 and all four
  capabilities. Neither gives xdg-decoration.
- GTK 4, libadwaita, Zed, libdecor and winit's frame draw a shadow in an invisible margin outside
  the window's geometry, which holds the resize handles (10 to 12 pixels, corners 24); GNOME's
  layout of buttons is `appmenu:close` by default, read through the portal; a double click
  maximizes, a secondary click opens the window's menu.
- On Windows, custom frames (Chromium, Zed, Windows Terminal) answer `WM_NCHITTEST` with the
  caption's, the buttons' and the edges' codes; Snap Layouts need `HTMAXBUTTON`. WinUI 3 and
  Electron reserve insets for the system's buttons.
- Chromium gives up the pointer's buttons and cancels touches once it asks a move.

A challenge of a first design, where the bar was a root of the program's stack, found: a modal
root stopping the bar, the palette and notifications taking it for the window's root, F6 reaching
it; menus and panels placed in the margins; the release that never comes after a move; Weston
ending a maximized window whose geometry is wrong; two tests that the bar breaks; a finger that
cannot move a window; capabilities never told hiding every button; a size that means the client
area on Windows and the window on Wayland. The decisions below answer them.

## Decision

**M6d.7e2 cut in three**, the owner's choice of 2026-12-13:

- **M6d.7e2a — uwui's bar under Weston and Mutter.** The frame, its bar, title, buttons and edges,
  the edges over the window's own pixels; the kinds of a point; the requests; Wayland's states and
  capabilities. M6d.7e's "Done when" is met here.
- **M6d.7e2b — The frame's shadow.** Margins outside the window's geometry, holding the edges and
  uwui's shadow, none on a maximized, fullscreen or tiled side, the surface with alpha where it
  has margins, measured at 4K.
- **M6d.7e2c — Windows' bar in uwui's layout.** A custom frame whose `WM_NCHITTEST` reads the kinds
  of a point, Snap Layouts on the button of maximizing; checked in CI and by hand in the Windows
  virtual machine.

**uwui draws the bar in a frame of its own**, the owner's choice: a root of uwui's, the lowest of
its target, apart from the program's stack. The application changes nothing; a host gives a
window's frame where the platform draws no bar (`Ui::set_window_frame`): its title, whether it is
maximized, fullscreen, tiled or active, and what the platform allows. The frame:

- shows the bar at the target's top, the title in its middle, the buttons at its end, mirrored
  from right to left, those that the platform allows;
- resizes by its edges, none while the window is maximized or fullscreen, none on a tiled or
  constrained side; no bar while fullscreen;
- is stopped by no modal root, is never the window's root, takes no focus, and F6 and Tab never
  reach it; a layer, a menu or a dialog, lies over it and takes the points that its box holds; a
  tooltip lets them through.

**What a root fills.** Every root that is no layer fills its target's content area: the target
less the frame's bar. A layer placed beside an element, a menu or a tooltip, lies within the whole
target; one placed at a point or floating, the palette, the notifications, a context menu or a
floating panel, within the content area, a floating panel dragged too. Elsewhere ADR-0268's rules
stand.

**The edges outside, with a shadow**, the owner's choice, at M6d.7e2b; until then, a band of four
logical pixels of the window's own, corners of 16 along each side. The same band serves later
where margins fall to zero: the lowest tier and less transparency.

**The buttons fixed**, the owner's choice: minimize, maximize and close, as a layout of names that
the desktop's own replaces once a host reads it (D-Bus, which M6d.8's accessibility brings).

**The kinds of a point**, public now, `Ui::point_kind(target, x, y)`, which replaces `Ui::covers`:
`Through`, `Interface`, `Caption`, `Button` (minimize, maximize, close) or `Edge` (8). A layer's
box comes first, then the frame, then the interface's rule of a press, which a modal root makes
every point's. Windows' `WM_NCHITTEST` reads it at M6d.7e2c.

The lead's, within them:

- **A press on the frame** asks the platform through the target's outputs, `Outputs::window`: an
  edge's resize at the press; on the caption, a move once the pointer passes the drag's threshold,
  a double click (400 ms) maximizing or restoring, a secondary press the window's menu; a button
  on its release over it, other buttons than the primary taken there and asking nothing. A move, a
  resize or a menu gives the press up in the interface: its release, if it comes, asks nothing. A move that asks one is taken, so that the host serves it at once, while
  the button is held.
- **The buttons** are a kind of their own, `Kind::WindowButton`, which the meaning reads as a
  button, its glyph the style's icons (`icons.minimize`, `maximize`, `restore`, `close`); the bar's
  height is `uwui::host::BAR_HEIGHT`, 36 logical pixels.
- **Sizes stay the content's** on every platform: `Opening::bar` gives the layer the bar's height,
  which Wayland's layer adds to the size and the smallest size where the host draws the bar, and
  takes away as xdg-decoration's mode says the compositor draws it.
- **The layer's requests**: `Layer::start_move`, `start_resize`, `show_menu`, `set_maximized`,
  `minimize`. Wayland's name the serial of the pointer's press on the window, the mouse's last or a
  finger's touch, and go at once; a finger whose touch the compositor takes leaves. X11 and
  Windows draw the bar and do nothing of them.
- **Wayland's configure** tells the states (maximized, fullscreen, tiled or constrained sides,
  activated) and `wm_capabilities`, all allowed where none is told; xdg_wm_base is bound up to 7.
  A configure that leaves the size to the window, as it leaves a maximized state, gives it back
  the size that it had last floating.
- **The tests**: uwui's frame unit tested; the layer's states, capabilities and serials; the series
  moves, resizes, maximizes, restores, minimizes and closes the window by its bar under Mutter
  through libei, and under Weston on Xvfb through its X11 backend, headless Weston taking no input.

## Alternatives considered

Of the owner's:

- **M6d.7e2 whole, or cut in two** with the shadow first: one session too long for the Deck, and
  Windows checked by CI alone.
- **The application places the bar** (GTK's header bar, Zed's title bar): supple, but an
  application that forgets it has no bar under Weston and Mutter. The marks of the frame, a kind of
  button and a caption, leave room for an application's own content in the bar later.
- **The edges inside, without a shadow**: simpler and opaque, but flat beside GNOME's windows, and
  the content's border pixels taken.
- **The desktop's layout of buttons read now**: a D-Bus dependency, and GNOME's default, close
  alone, which the series could not minimize through.

Of the lead's:

- **The bar as a root of the program's stack**: the faults that the challenge found.
- **`Ui::covers` kept beside the kinds**: two ways to ask one question.
- **The edges known by the host alone**: the same geometry asked twice, and Windows' hit test
  needs it in one answer.
- **The bar drawn on a surface of its own** (libdecor, winit's frame): another surface per window,
  and not uwui's look.

## Consequences

- `uwui`: `Ui::set_window_frame`, `Ui::point_kind`, `host::{WindowFrame, Tiled, Edge,
  WindowButton, PointKind, WindowRequest, BAR_HEIGHT}`, `Outputs::window`, `Kind::WindowButton`,
  four icons of the style; `Ui::covers` gone. A pointer's move may be taken.
- `slime-input`: two diagonal shapes of the cursor.
- `uwui-windowing`: `Opening::bar`, `Configured`'s states, `Tiled`, `Allows`, `Edge`, five
  requests.
- `uwui-desktop`: each window's frame told to the interface, the requests served, a close by the
  bar asked of the application; `Window::size` the content's.
- The series gains a row, `uwui's host's bar's parts`, and runs Weston on Xvfb for it.
- Debt ([`debt.md`](../debt.md)): the shadow (M6d.7e2b), Windows (M6d.7e2c), the desktop's
  layout of buttons, Weston's window menu and cursor over the edges, the bar's height a constant.

## Validation and reconsideration

- Checked by `uwui`'s `frame` tests, the layer's unit tests and the series' row.
- Reconsidered if a compositor of the series gives xdg-decoration's server side to every window,
  or if the editor's own bar of menus moves into the window's bar.
