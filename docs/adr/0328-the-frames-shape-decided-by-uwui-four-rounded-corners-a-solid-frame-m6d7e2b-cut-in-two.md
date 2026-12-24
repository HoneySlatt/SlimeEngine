# 0328. The frame's shape decided by uwui, four rounded corners, a solid frame; M6d.7e2b cut in two

- Status: Accepted; supersedes in part
  [0326](0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md)
  (what M6d.7e2b delivers, the edges outside the window),
  [0237](0237-the-users-text-size-and-less-motion-density-and-contrast-by-names.md) (when less
  transparency joins `Preferences`), [0137](0137-the-canvas.md) and
  [0243](0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md) (the canvas's
  pipelines, and what it draws over); superseded in part by
  [0334](0334-windows-bar-in-uwuis-layout-dwms-frame-kept-windows-caption-the-point-asked-of-the-host-m6d7e2c-cut-in-two.md)
  (Windows' system drawing its own frame) and by
  [0337](0337-yuna-in-westons-place.md) (where the shadow's pixels are seen)
- Date: 2026-12-14

## Context

[ADR-0326](0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md) gave
M6d.7e2b margins outside the window's geometry, holding its edges and uwui's shadow, none on a
maximized, fullscreen or tiled side, falling to zero on the lowest tier and under less
transparency. Until then, the frame resizes by a band of four logical pixels of the window's own.

The facts, read on 2026-12-14 in the repository:

- uwui's frame is the lowest root of its target, which fills the window's whole image. The modal
  dimming, every layer's box and the menus' shadows (27 pixels of blur and 6 of offset in the base
  theme) reach the image's edge.
- The canvas draws a shadow as one quad over its box and three deviations around it, with one
  pipeline, over what its target holds
  ([ADR-0137](0137-the-canvas.md), [ADR-0243](0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md)).
- The desktop host configures every surface `Opaque` and clears it black.
- uwui knows no tier at run time; the host knows whether its adapter renders on the processor.
  `Preferences` holds the size of text and less motion alone: ADR-0237 left less transparency to
  the reader of the system's preferences, at uwui's first stage.

The field, read on 2026-12-14 in current sources (survey kept outside the repository):

- xdg-shell: the window geometry is double-buffered, in whole logical pixels, and may lie inside
  the surface. A maximized window's geometry must equal the configure's size; a tiled side should
  draw no shadow. Weston 14 to 16 end a client whose maximized geometry differs from it, and move a
  floating window by its surface's corner when its margins change; Mutter keeps the geometry in
  place. Both pick the pointer's surface by its input region.
- fractional-scale-v1: the image is the whole surface's size times the scale, rounded once.
- Mesa's Vulkan driver gives `Opaque` an image without alpha and never sets an opaque region;
  wgpu's `Auto` never picks `PreMultiplied`.
- GTK 4 and libadwaita: margins from the window's shadow, 25 pixels, the same active and inactive
  so that the window never jumps; the input region the window and 12 pixels around it, corners 24
  along each side; four corners of 15 pixels; the opaque region within the rounded corners; the
  geometry and regions sent with the next frame's commit; the shadow drawn as a ring, never under
  the window; a solid frame, its handles inside, where there is no compositing. Chromium and Zed
  keep their margins and shadow in their own frame as well.

A challenge of a first design, where the layer decided the margins and the frame drew a box under
the window, found: menus' shadows and the modal dimming painted on the desktop beyond the window;
the margin and the shadow it holds in two places; a window that jumps on Weston as its margins
change; the shape sent at the configure's acknowledgement rather than with the image; the surface's
alpha lost to a lost device; two tests of the series that the margins break; a window's fill
drawn under the program's own fill; and a shadow that Mutter's headless output cannot show in CI.
The decisions below answer them.

## Decision

**M6d.7e2b cut in two**, the owner's choice of 2026-12-14:

- **M6d.7e2b1 — uwui's frame with margins, drawn cheaply**: the frame's shape decided by uwui,
  every item but the frame's shadow clipped to the window, the shadow drawn in the ring, the
  rounded corners, less transparency's preference; tested offscreen, measured at 4K and on the
  Deck.
- **M6d.7e2b2 — Wayland gives the frame its margins**: the shape applied at the present, the image
  rounded once, the surface's alpha, the solid frame's causes in the host, the series under Weston
  and Mutter.

**uwui's frame decides the window's shape**, the owner's choice: its margins on each side and its
corners' radii, from its look and the states that the host tells it; the host gives that shape
to the platform's layer, which applies it and decides nothing. A target's image holds the margins;
the *window's rect* is the image less the margins; its *content area* the window's rect less the
bar. The program's roots, every layer and the modal dimming lie and are clipped within the
window's rect; only the frame's shadow draws in the margins.

**The margins**: the frame's shadow's extent on each side, active or not, and the edges' reach at
least, 12 logical pixels; none on each side of a maximized or fullscreen window, none on a tiled
side. A point of a margin within the reach is an edge, its corners 24 along each side; beyond it,
`Through`.

**Four rounded corners**, the owner's choice: the look's radius on a corner whose two sides are
neither tiled nor maximized nor fullscreen, 0 elsewhere; the program's content clipped to them.

**A solid frame**, without margins, shadow or rounded corners, its edges the band of four logical
pixels of the window's own: under less transparency; on the lowest tier, which the host knows as an
adapter that renders on the processor, unless a switch of the host's forces the frame's shadow, so
that the series draws it on lavapipe; where the surface offers no premultiplied alpha. X11's and
Windows' systems draw their own frames.

**Less transparency joins `Preferences` now**, the owner's choice: the frame is its first reader.
The program sets it until the reader of the system's preferences, at uwui's first stage; a change
applies at once, and the window moves once on Weston by its margins.

The lead's, within them:

- **The shadow in the ring**: a shadow under an opaque box is drawn outside the box alone, as four
  strips and four corner squares that never overlap, its hole taken from the box as it is drawn.
  The frame's outline is a sharp shadow of its own.
- **The window's colour**: the image is cleared with it; a host clears nothing itself where the
  interface draws the window.
- **The canvas** draws a display list's window first: the target cleared with its colour, the
  first shadow written into the margins by a second pipeline of the same shader, whose items
  replace what the target holds, and every later item kept within the window's rounded corners;
  one draw for each run of one image, a run of replacing items its own. Elsewhere it draws over
  what its target holds, with the first pipeline, as before. A host that draws views into a
  window's image before the canvas gives that window no frame of uwui's: the clear would erase
  them.
- **At the present**: the geometry, always set, the viewport, and the input and opaque regions go
  with the commit that carries the image drawn for them, sent before the present as the frame's
  signal is; the configure is still acknowledged as it comes.
- **The surface's alpha** is part of its configuration, carried through a lost device and a
  surface made again: premultiplied while the window has margins or rounded corners, opaque
  otherwise.
- **Tests**: offscreen, the frame's shape, the clip to the window and the ring at M6d.7e2b1; in
  the series at M6d.7e2b2, the geometry, regions and image's format in the protocol, a press in a
  margin resizing, a click beyond it passing through, nothing outside a maximized window; the
  shadow's pixels seen under Weston, and by hand on GNOME, Mutter's headless output having none to
  read.

## Alternatives considered

Of the owner's:

- **M6d.7e2b whole**: one session too long for the Deck; **cut in three**, the rounded corners
  apart: they reuse the clip to the window, little to gain.
- **The host draws the shadow around uwui's image**: uwui untouched, but the edges known twice,
  which ADR-0326 refused, a second display list for the shadow, and the shadow outside uwui's look.
- **The two top corners rounded**, as GTK's default theme and Chromium: no content clipped, but
  square corners beside GNOME's, macOS's and Windows 11's windows; **none rounded**: plainer still.
- **No lowest tier until the host knows its tier**: simpler, but the card's promise unkept; **the
  program choosing light effects**: nothing lightens by itself.
- **Less transparency applied at the next configure**: no jump on Weston, but a change unseen
  until the window is resized; **left to uwui's first stage**: the card unkept.

Of the lead's:

- **The margins decided by the platform's layer**: the margin and the shadow that it must hold in
  two places, and the layer told the look's radii.
- **The shape sent at the acknowledgement**: wrong when no frame follows, or two configures come
  before one.

## Consequences

- `uwui`: `WindowFrame`'s shape read back by the host, the window's rect and content area,
  `Preferences::reduced_transparency`; the canvas's hole and window mask in `uwui-render`, and a
  second pipeline, which a renderer makes at its first canvas that draws a window, so that a
  program that draws none, as on X11 and Windows, pays nothing for it.
- `uwui-windowing` and `uwui-desktop`: the shape applied at the present, the surface's alpha, the
  solid frame's causes (M6d.7e2b2).
- The series' bar test reads the window's geometry from the protocol.
- Debt ([`debt.md`](../debt.md)): a tiled side has no edge; the minimal tier's machine keeps the
  shadow, unmeasured; the compositor's share of the cost and the power unmeasured.

## Validation and reconsideration

- Checked by `uwui`'s frame tests, the canvas's tests and benchmark, and the series' row.
- Reconsidered if a compositor of the series moves a window by its geometry as its margins change,
  or once the host knows its tier.
