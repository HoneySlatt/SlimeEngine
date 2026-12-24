# 0332. The frame's shadow forced by a variable of the environment; its pixels read on Weston's screen

- Status: Accepted; superseded in part by
  [0337](0337-yuna-in-westons-place.md) (Weston's screen read by a test)
- Date: 2026-12-14

## Context

[ADR-0328](0328-the-frames-shape-decided-by-uwui-four-rounded-corners-a-solid-frame-m6d7e2b-cut-in-two.md)
makes uwui's frame solid on an adapter that draws on the processor, the lowest tier, "unless a
switch of the host's forces the frame's shadow, so that the series draws it on lavapipe", and has
the series see the shadow's pixels under Weston. It left open the switch's form and how the series
reads a screen.

The facts, read on 2026-12-14:

- The series and `scripts/check.sh` draw with lavapipe, an adapter on the processor: without the
  switch, no test sees the margins.
- Yuna, where `scripts/check.sh` runs the windowed checks, takes the windows' bars on its side
  (xdg-decoration) and draws none: uwui draws no frame there, and only Weston and Mutter show it.
- Weston 16's `weston-screenshooter` writes the screen to a PNG file where Weston runs with
  `--debug` and a renderer that keeps an image, pixman's; its desktop shell's background is a
  pattern. Mutter's headless output keeps no image to read.
- `png` is a dependency of the workspace already, used by `uwui-mcp`, `slime-mcp` and `slime-cook`.

## Decision

The owner's choices, of 2026-12-14:

- **The switch is a variable of the environment**, `UWUI_FRAME_SHADOW`, set to a value neither
  empty nor `0`, read by the desktop host as it starts and told in its log, as Windows' layer reads
  `UWUI_COVERED_DRAWS`. The program has no say: ADR-0328 refused the program
  choosing its light effects. It serves the tests, and a person on a machine without a GPU who
  wants the shadow.
- **The series reads Weston's screen in a test of `uwui-desktop`**, `png` its dev-dependency:
  headless Weston runs with pixman's renderer and `--debug`; the test takes the screen before the
  window opens and once it rests, and compares them, the background's pattern then cancelling out.

The lead's, within them:

- **The layer's request.** `Layer::set_shape` gives a window the frame's shape before each image is
  drawn and answers how the image is drawn then, its size rounded once with the margins; the
  window's geometry, the image's scale and size, and the input and opaque regions are sent just
  before the present, with the frame callback, only where they changed. The buffer's scale and the
  viewport's destination, sent at the configure's acknowledgement before, go there too, so that one
  commit carries a whole shape.
- **The input region** is one rectangle, the window and the edges' reach into each margin, which
  uwui's shape now tells (`WindowShape::reach`); **the opaque region** the window less a square at
  each rounded corner, in three rectangles at most.
- **The frame's solid causes** are told to uwui whenever they change: the adapter on the processor
  without the switch, a surface without premultiplied alpha, or none yet; a device replaced or a
  surface made again may change them.

## Alternatives considered

- **A field of `WindowSettings`**, or both it and the variable: the program would choose a light
  effect, and two ways would do one thing.
- **A decoder of PNG in `scripts/compositors.py`**, no dependency added: forty lines of decoding to
  keep, and a check outside cargo's tests.
- **Finding the window on the screen by its colour**, from one screen alone: the look's colours
  change with the theme, and the background's pattern varies under the shadow.
- **The regions sent as the shape changes**, before the image drawn for it: a commit by a frame
  drawn at the old size would carry them.

## Consequences

- `scripts/compositors.sh` starts headless Weston with `--renderer=pixman --debug`.
- The tests of the frame, `rest`'s, run under Weston and Mutter, in CI's series; in Yuna they say
  that the compositor draws the bar, and do not run.
- On the lowest tier, a person may force the shadow, at the cost that the minimal tier's machine
  has not measured ([`debt.md`](../debt.md)).
