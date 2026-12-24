# Plan

This file holds the current stage's status, the milestone in progress, and
the checks by hand that wait for the owner; [`glossary.md`](glossary.md) defines a *stage* and a
*milestone*.

- The stages in progress, whole: [`stage-6d.md`](stage-6d.md), and [`stage-7.md`](stage-7.md) beside it.
- The known debt still open: [`debt.md`](debt.md).
- The finished stages and their releases: [`history.md`](history.md).
- Direction beyond this stage: [`ROADMAP.md`](ROADMAP.md).
- Decisions: [`adr/`](adr/README.md).

Every milestone ends with the definition of done in [`AGENTS.md`](../AGENTS.md#definition-of-done),
and is checked on Windows ([ADR-0014](adr/0014-amend-roadmap-for-stage-2-and-windows.md)).

## Current

- Stage 6d, uwui leaving the engine, for 0.7: [`stage-6d.md`](stage-6d.md), its whole plan.
- Stage 7, the runtime's systems, opened beside it on 2026-12-24 ([ADR-0345](adr/0345-the-engines-runtime-beside-uwuis-stages-its-design-and-a-trial-first.md)): Track D.
- The radar ([ADR-0323](adr/0323-a-radar-of-what-is-new-read-at-each-stages-audit-and-at-most-two-months-apart.md)):
  read on [2026-12-13](radar/2026-12-13.md); next, before 2027-02-13.
- As many tracks as can advance at once (the owner, 2026-12-24), each milestone in its session:
  - Track A, uwui's core, in the main checkout: M6d.9a, cut in five
    ([ADR-0246](adr/0246-one-core-for-agents-cut-in-five-a-session-without-input-or-output.md)):
    done to M6d.9a3b1; next, [M6d.9a3b2](stage-6d.md#m6d9a3b2--the-persons-choice);
    after M6d.9b, [E1](stage-6d.md#e1--the-elements-contract), before M6d.10a.
  - Track B, Windows, on hosted machines:
    done to M6d.7c3b, with [F1](stage-6d.md#f1--images-that-never-queue-up); next, what is left of
    [H1](stage-6d.md#h1--windows-checks-by-hand-made-on-hosted-machines).
  - Track C, macOS, likewise: done to M6d.7d2a; next, [M6d.7d2b](stage-6d.md#m6d7d2b--macoss-sizes-several-windows-and-an-application-without-one).
  - Track D, the runtime: [`stage-7.md`](stage-7.md), its order and rules; M7.1 done,
    [the minutes of play](minutes-of-play.md) written; next, [M7.0b](stage-7.md#m70b--the-trial),
    and beside the design [M6c.6a](stage-6c.md#m6c6--levels-of-several-files-and-links).
  - M6d.10a, D1, M6d.11, M6d.10b and M6d.12 run alone, in this order
    ([ADR-0300](adr/0300-m6d10-cut-in-two-what-the-move-needs-before-it-uwuis-first-stage-planned-after.md)).
  - Timed measures and shared files: one session at a time.
- Waiting for the owner: calibrating the new machine, the go given on 2026-12-24, the owner to say when it is at rest ([ADR-0335](adr/0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md)); deleting the branches `m6d1b-bench`, `m6d4a-prototype` and
  `m6d5a-prototype`, the last two linked by measurements; the
  [checks by hand](#checks-by-hand-waiting-for-the-owner).
- Then, beside uwui's stages: Stage 6e's first milestone, Stage 7's systems, and the rest of
  Stage 6c ([`stage-6c.md`](stage-6c.md)), each part that draws an interface after the stage of
  uwui's that it needs.

## Status

| Milestone | Status |
|---|---|
| [M6d.0a to M6d.3c3, and C1](stage-6d.md#where-it-stands) | Done |
| [M6d.4, M6d.5, M6d.6 — The canvas, the host's API, the compositors](stage-6d.md#m6d4--the-canvas-in-uwui-on-wgpu) | Done |
| [M6d.7a1 to M6d.7e2c2 — The host: core, Wayland, X11, Windows, several windows, uwui's frame](stage-6d.md#m6d7a1--the-hosts-core-and-its-wayland-window) | Done |
| [M6d.7d — The rest of M6d.7](stage-6d.md#m6d7d--macos) | M6d.7d1 and M6d.7d2a done; M6d.7d2b planned; M6d.7d3 and M6d.7d4 after uwui's 1.0 |
| [M6d.8 — The desktop host: clipboard, input methods, accessibility](stage-6d.md#m6d8--the-desktop-host-clipboard-input-methods-accessibility) | Planned |
| [M6d.9a1a to M6d.9a3b1 — The wire to agents' levels](stage-6d.md#m6d9a1a--the-new-wire-under-todays-meaning) | Done |
| [M6d.9a3b2, M6d.9a3b3 — The person's choice, and previews](stage-6d.md#m6d9a3b2--the-persons-choice) | Planned |
| [M6d.9b — Actions declared once](stage-6d.md#m6d9b--actions-declared-once) | Planned |
| [V1, S1a to S1c, R1 — Documents versioned, saves migrated, Rust 1.100](stage-6d.md#v1--uwuis-documents-versioned) | Done |
| [F1 — Images that never queue up](stage-6d.md#f1--images-that-never-queue-up) | Done |
| [H1 — Windows' checks by hand, on hosted machines](stage-6d.md#h1--windows-checks-by-hand-made-on-hosted-machines) | First part done |
| [E1 — The element's contract](stage-6d.md#e1--the-elements-contract) | Planned |
| [M6d.10a — What the move needs](stage-6d.md#m6d10a--what-the-move-needs) | Planned |
| [D1 — The decisions consolidated](stage-6d.md#d1--the-decisions-consolidated) | Planned |
| [M6d.11 — The move](stage-6d.md#m6d11--the-move) | Planned |
| [M6d.10b — uwui's first stage planned](stage-6d.md#m6d10b--uwuis-first-stage-planned) | Planned |
| [M6d.12 — The audit of Stage 6d](stage-6d.md#m6d12--the-audit-of-stage-6d) | Planned |
| [M7.0a to M7.0c — Stage 7's design: minutes of play, a trial, the contracts](stage-7.md#the-design) | M7.0a done |
| [M7.1 — An asset kind in one place](stage-7.md#m71--an-asset-kind-in-one-place) | Done |
| [M7.2 and M7.3 — The simulation's host apart, what agents compare](stage-7.md#the-foundations) | Planned |

## Decisions for the owner's review

None waits.

## Ideas waiting for their milestone

From two outside reviews, kept by the owner on 2026-11-10; each joins its milestone at its start.

- uwui's first stage: a channel's capacity, and its messages told apart, last value, kept events,
  large changes in parts ([ADR-0211](adr/0211-the-executor-and-other-threads-through-channels.md)).
- A milestone that fixes a huge text's costs in a field, the owner's choice of 2026-11-13
  ([ADR-0255](adr/0255-the-clipboard-through-the-outputs-and-the-hosts-questions.md)): placed
  when Stage 6d's audit plans uwui's first stage.
- Later: cells loaded under a budget before Stage 10a's formats; a view's durable state keyed
  apart from its path; themes' parts tried on hard components; few concepts to start with; early
  trials of mobile and web life cycles.

From the review of the architecture of 2026-11-16 ([`debt.md`](debt.md#left-by-the-review-of-the-architecture-before-m6d10)):

- M6d.10b: the milestone that versions agents' families by major and minor
  ([ADR-0278](adr/0278-families-versioned-by-major-and-minor-tools-speaking-several-majors.md)).

## Checks by hand waiting for the owner

The owner makes them together (2026-10-20). A milestone adds its own once done; a check
made leaves the list, its result in its milestone, then in [`history.md`](history.md). The game
runs with `--new --save <a file of its own>`. After Stage 6e's first milestone, a check naming
*Hunna Wood* runs on `games/open-world` ([ADR-0219](adr/0219-test-games-in-place-of-hunna-wood.md)).

No virtual machine for Windows (the owner, 2026-12-24), but for the first measure below: hosted machines make its checks,
[H1](stage-6d.md#h1--windows-checks-by-hand-made-on-hosted-machines) saying which are made and which
are left. Where a line below or a card names the Windows virtual machine, H1 answers it. The owner
keeps what they cannot tell.

- **Frames just in time on Windows** (M6d.7c3b): on a graphics card, in the virtual machine that the
  owner offered on 2026-12-24 to give it to, and starts alone, the other sessions' work pushed first.
  From the artifact `slime-examples-windows` of `main`'s last CI run, unpacked in one folder:
  `powershell -ExecutionPolicy Bypass -File windows-host-times.ps1`; its `times.txt` decides the default
  ([ADR-0341](adr/0341-windows-images-times-from-dxgis-statistics-borrowed-from-wgpu-just-in-time-asked-until-measured.md)).
- **A Windows PC with a graphics card, where there is one** (H1): speed and a real driver, sixteen
  passes to a submission included; the raw motion and the cursor held; displays of two scales and
  rates; Windows 11 itself; Narrator's voice; a sleep and a hibernation; a touch screen and a pen.

- **The very modest laptop** (M6d.0c): its inventory, given on 2026-11-06 from `lshw -short` and
  `inxi -CGmSz`, lacks its display's size and rate, its storage and its Vulkan driver, which
  `nix-shell -p inxi pciutils vulkan-tools --run "inxi -GDz; vulkaninfo --summary"` and
  `niri msg outputs` give; then its measures.
- **The music player's Android prototype** (M6d.0c): written in Compose and measured on the Pixel.
- **The system's dialog, the cursor held and the raw motion** (M6c.1b): on the owner's Linux
  desktop; the cursor and the motion also on X11 through XWayland.
- **Flying and orbiting in the zone** (M6c.2a): on the owner's Linux desktop and through XWayland.
- **Picking in the zone** (M6c.2b): on the owner's Linux desktop and X11 through XWayland; Alt and a click
  with a mouse of a fine resolution, which must not read it as an orbit.
- **Two viewports and Blender's way** (M6c.2c): on Linux.
- **The handles** (M6c.3a): their feel, their hit areas and the snapping, in the yard and the zone.
- **Creating and arranging** (M6c.3b): creating, duplicating, copying between the yard and the
  zone, grouping and nudging, on Linux.
- **Placing prefabs and the history panel** (M6c.3c), with agents' names: in the yard and the zone,
  and in the Windows virtual machine.
- **Play, and edits while playing** (M6c.4a, M6c.4b): Play, Pause, Step and Stop with *Hunna
  Wood* and the yard, on Linux.
- **Building the game again** (M6c.4c): a change of *Hunna Wood*'s rules built and started again,
  on Linux.
- **The hierarchy** (M6c.5a): on the zone; read by Orca on Linux and by Narrator in the Windows
  virtual machine.
- **Reparenting by drags** (M6c.5b): on the zone.
- **Hiding and locking** (M6c.5c): parts of the zone; a drop
  onto what is hidden or locked, end to end, which tests check through the casts alone.
- **The regions of tabs** (M6c.5d): resized and rearranged, on Linux.
- **Layouts kept, floating and closed panels** (M6c.5e): a layout kept across starts, a panel
  floated, moved and sized by its bar and its corner, closed and opened again where it was, on
  Linux.
- **Shortcuts on macOS** (M6d.3c1): the editor's menus and sheet of shortcuts in the macOS virtual
  machine, `⇧⌘Z` and Apple's symbols; ⌘C, ⌘V and ⌘Z, Option and the arrows, and Option typing a
  character, in a field; Blender's `Alt+A`, whose logical key Option changes; Option alone, which
  opens the bar of menus.
- **Layouts migrated** (M6d.3c2): the editor's layout as kept before 0.7, on Linux and in the
  Windows virtual machine, shown as it was at the first start of an editor of 0.7, then kept in
  `<program's name>.layout.kdl`; an editor before 0.7 started after it, which keeps its own.
- **Input methods as the host's outputs** (M6d.5c1): on the owner's Linux desktop with an input
  method of Japanese or Chinese, and in the Windows virtual machine with Microsoft's: a
  composition in a field of the editor, its window beside the moving caret; the focus moved to
  another field and back, mid-composition, each composition ended and the next starting clean.
- **The clipboard through the outputs** (M6d.5c2): on the owner's Linux desktop and in the Windows
  virtual machine, copy, cut and paste in a field of the editor, by the keys and between it and
  another program; the editor's own copy and paste of entities; on macOS, whether ⌘V asks the
  person before the engine reads, in a field and for the editor's paste.
- **A suspend counted** (M6d.5b): the editor on Linux and in the Windows virtual machine, a
  notification shown, the machine suspended for a minute, the pointer moved as it wakes: the
  notification gone at that frame, and the log telling the time suspended.
- **Play by events** (M6d.9a1b2): `play.zone` on the owner's desktop, its time to control now from
  the first `play/time` whose `held` is false; in the Windows virtual machine, Play's toolbar
  following a pause made from the dev overlay, and Stop, the game's end seen at once.
- **A covered window at rest** (M6d.5c3b): *Hunna Wood* paused, its dev overlay open, the pointer
  leaving its window as another covers it, in the Windows virtual machine, the macOS one and on
  bare X11 (M6d.5e1): no frame asked while covered, drawn again once shown.
- **Each window's size and scale** (M6d.5e2): the editor in the Windows virtual machine moved
  between screens of two scales, and its scale changed while it runs: laid out again at once,
  sharp; minimized and restored as it was.
- **An application on uwui's desktop host** (M6d.7a1 to M6d.7e2c2): `UWUI_TRACE=<file> cargo run
  -p uwui-desktop --example application -- --commands` on the owner's desktop: its window and bar,
  pointer on its buttons, list and dialog, rest; two windows, the bar:
  [M6d.7e1a](stage-6d.md#m6d7e1a--several-windows-on-linux)'s and
  [M6d.7e2a](stage-6d.md#m6d7e2a--uwuis-bar-under-weston-and-mutter)'s cards; closed by its button, then Ctrl+C; typing
  with the owner's layout: dead keys, Compose, a key held, the I-beam over its field; sharp on
  displays of two scales; its list scrolled fast, variable refresh on and off, smooth, few `missed` in its trace.
  On GNOME, [M6d.7e2b2](stage-6d.md#m6d7e2b2--wayland-gives-the-frame-its-margins)'s, in its card.
  On Xwayland (`env -u WAYLAND_DISPLAY`): pointer, wheel, rest; resized mid-scroll, `shown`
  lagging its frame as before; typing, layouts, cursors, `Xft.dpi` 144, touch.
  Suspended, deep then s2idle, at rest, Wayland, Xwayland: `resumed after <seconds> s`.
  In the Windows virtual machine,
  [M6d.7c1 to M6d.7c4](stage-6d.md#m6d7c1--windows-window-frames-and-pointer)'s, in their cards;
  [M6d.7e1b](stage-6d.md#m6d7e1b--several-windows-on-windows)'s and
  [M6d.7e2c1](stage-6d.md#m6d7e2c1--windows-frame-around-uwuis-bar)'s, in their cards.
  On the owner's Windows devices, [M6d.7e2c2](stage-6d.md#m6d7e2c2--windows-buttons-and-snap-layouts)'s.
- **Attaching** (M6d.9a3a2c2a, M6d.9a3a2c2b): in the Windows virtual machine, the `interface`
  example, `UWUI_AGENTS=listen`, and `application`, `--features agents`, *Agents* clicked:
  `attach_program`, the prompt legible, clicked, *Detach*.
- **A secret field heard** (M6d.9a3a1): the `interface` example's, by Orca and by Narrator in the
  Windows virtual machine: a password, nothing spelled.
- **The interface's waits** (M6d.9a2c4b): in the Windows virtual machine, `wait_for_elements`
  until the editor's *Open a level…* dialog, or paused *Hunna Wood*'s world panel, closes.
- **Focus, a lost surface** (M6d.5e1): the editor on Linux and in the Windows virtual machine,
  left by Alt and Tab, Alt held or mid-drag: no bar in focus, nothing dropped; *Hunna Wood*'s
  button that loses the surface, on Direct3D 12: drawn again.

## Known debt

The open known debt, 267 items, is in [`debt.md`](debt.md).
