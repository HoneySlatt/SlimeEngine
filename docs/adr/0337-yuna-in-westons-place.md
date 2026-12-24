# 0337. Yuna in Weston's place: a compositor of the series, and the one that starts and resources are measured in

- Status: Accepted; supersedes in part [0189](0189-first-measures-of-time.md) and
  [0193](0193-first-measures-of-resources.md) (the compositor that the measure runs in),
  [0195](0195-a-series-of-headless-compositors.md) (the series' compositors),
  [0321](0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)
  (the series and the measures left as they were),
  [0326](0326-uwuis-bar-in-a-frame-of-its-own-the-kinds-of-a-point-m6d7e2-cut-in-three.md) (the
  compositors that the series tests uwui's bar in),
  [0328](0328-the-frames-shape-decided-by-uwui-four-rounded-corners-a-solid-frame-m6d7e2b-cut-in-two.md)
  (where the shadow's pixels are seen) and
  [0332](0332-the-frames-shadow-forced-by-a-variable-of-the-environment-its-pixels-read-on-westons-screen.md)
  (Weston's screen read by a test)
- Date: 2026-12-24

## Context

[ADR-0321](0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)
moved the windowed checks of `scripts/check.sh` from a headless Weston to a headless Yuna, the
owner's own compositor, whose seat takes virtual keys and pointer. Weston stayed for two uses: a
column of the series ([ADR-0195](0195-a-series-of-headless-compositors.md)), and the measures of
`scripts/start-times.sh` and `scripts/resources.sh` until they were next made. The project then
kept two compositors for one role.

The facts, read or observed on 2026-12-24:

- Headless Weston takes no input: in the series, the keys, the cursor and the clipboard's round
  trip did not run there, and uwui's bar needed Weston started again as a window of Xvfb's.
- Weston is no desktop that people use: sway, KWin, Mutter and Xvfb already stand for the families
  that they do.
- Weston alone of the series gave integer scales only and `CLOCK_MONOTONIC_RAW` as its
  presentation's clock, lacked `wp_cursor_shape_v1` and `xdg_activation_v1`, and had a screen that a
  test could read under uwui's own frame ([ADR-0332](0332-the-frames-shadow-forced-by-a-variable-of-the-environment-its-pixels-read-on-westons-screen.md)).
- Yuna lets programs copy its screen, but answers xdg-decoration with the server's side, always,
  and draws no bar: uwui never draws its frame there.
- The project measures on a new machine, whose baselines are all still to be taken, as it is
  calibrated ([ADR-0335](0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md)).

## Decision

The owner's: Weston leaves the project, and Yuna is used wherever it can be.

**The series** is Yuna, sway, KWin and Mutter, headless, and X11 through Xvfb. Yuna is the
compositor that the checks run in; each of the others is the reference of a family. What the
series checks, its input for each family and its jobs stay as ADR-0195 and
[ADR-0240](0240-the-series-input-its-table-and-its-jobs.md) decide; Yuna takes wlroots' virtual
pointer and keyboard, as sway does.

**The measures.** `scripts/start-times.sh` and `scripts/resources.sh` run in a headless Yuna of
their own, on a seat whose windows float at the size that they ask, on outputs that keep Weston's
sizes, scales and 60 Hz; with `--gpu`, Yuna draws on the machine's GPU too. No figure
compares across compositors: each measure takes a new baseline in Yuna. The two measures that give
a person's input stay in sway for now ([`debt.md`](../debt.md)).

**uwui's own frame** is tested in the series under Mutter alone: its bar's parts, its margins,
regions and alpha. Its shadow's pixels are tested where uwui draws them (`uwui-render`'s
`drawing` test), and on no compositor's screen until Yuna offers an option that leaves the frame to
the program. The variable `UWUI_FRAME_SHADOW` stays, as ADR-0332 decides it.

## Alternatives considered

- **Weston kept in the series alone**: its singular traits stay checked, for a compositor
  that no one uses as a desktop, that takes no input and that needs a second start under Xvfb.
- **The shadow's test moved to Mutter**: its headless output keeps no image to read.
- **The measures' output at 240 Hz**, the owner's display: the time to a first image would then
  change with the compositor and with the rate at once.
- **All four measures moved now**: each changes with its new baseline, which waits for the
  calibration; the two in sway already have a person's input.

## Consequences

- In the column that was Weston's, the series now observes the keys, the cursor, the clipboard and
  the fractional scale.
- Nothing runs any more on a compositor of integer scales alone, on another presentation clock than
  `CLOCK_MONOTONIC`, or without the cursor's shapes or activation, nor reads the shadow on a screen:
  [`debt.md`](../debt.md) says what is still tested, and how.
- uwui's frame depends on Mutter alone in CI.
- `png` leaves the tests of `uwui-desktop`, and Weston the development shell.
- Reconsidered if a person reports a compositor whose behaviour only Weston showed.
