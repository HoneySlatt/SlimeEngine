# Stage 7, the runtime's systems

This file holds Stage 7's plan: its order, its rules and each milestone in full.
[`PLAN.md`](PLAN.md) holds its status beside the other tracks'. The stage's goal, contents and exit
are the [roadmap's](ROADMAP.md#stage-7--runtime-systems--08). When the stage ends, its summary goes
to [`history.md`](history.md) and this file is removed; its text stays in git.

## Where it stands

- Opened on 2026-12-24, as Track D, beside Stage 6d and then beside uwui's stages
  ([ADR-0345](adr/0345-the-engines-runtime-beside-uwuis-stages-its-design-and-a-trial-first.md)).
- Its decisions: the games that lead it and the minutes of play
  ([ADR-0346](adr/0346-three-games-lead-realistic-in-two-views-stylised-action-2d-a-minute-of-play-for-the-others.md));
  characters and their performances
  ([ADR-0347](adr/0347-one-performance-system-for-every-style-characters-made-in-blender-acted-and-retouched-in-the-engine.md));
  the level of each system
  ([ADR-0348](adr/0348-the-engine-its-official-modules-and-the-game.md)); what each system brings
  with it
  ([ADR-0349](adr/0349-each-system-arrives-whole-its-format-its-preview-its-tools-for-agents-and-its-check.md));
  what the genres ask
  ([ADR-0350](adr/0350-what-the-genres-ask-written-into-the-roadmap.md)).
- The minutes of play are written ([`minutes-of-play.md`](minutes-of-play.md)); the eight needs that
  no stage served are placed
  ([ADR-0352](adr/0352-the-needs-that-no-stage-served-found-by-the-minutes-of-play.md)).
- An asset kind is made in one place: [M7.1](#m71--an-asset-kind-in-one-place).
- The trial is done, on code thrown away: [M7.0b](#m70b--the-trial).
- Next: [M7.0c](#m70c--the-contracts-decided), with the owner, and beside the design, a track of its
  own, [levels of several files](stage-6c.md#m6c6--levels-of-several-files-and-links), whose first
  part, M6c.6a1, is done.

## The order

| Step | Milestones | May begin |
|---|---|---|
| The design | [M7.0a](#m70a--the-minutes-of-play), [M7.0b](#m70b--the-trial), [M7.0c](#m70c--the-contracts-decided) | now, in this order |
| The foundations | [M7.1](#m71--an-asset-kind-in-one-place); [M6c.6a](stage-6c.md#m6c6--levels-of-several-files-and-links), levels of several files | now, beside the design, one at a time |
| The host | [M7.2](#m72--the-simulations-host-apart) | after M7.0c, [M6d.9a3b](stage-6d.md#m6d9a3b--rights-and-previews-before-applying) and [F1](stage-6d.md#f1--images-that-never-queue-up); if it is not merged when [M6d.10a](stage-6d.md#m6d10a--what-the-move-needs) is ready, M6d.10a goes first and it follows the move |
| Agents compare | [M7.3](#m73--what-agents-compare-and-find) | after [M6d.9b](stage-6d.md#m6d9b--actions-declared-once); before M6d.10a, or after the move |
| The first new crates | cut by M7.0c | from M6d.10a to M6d.12, on their branch, nothing merged |
| The systems | [cut by M7.0c](#the-systems-cut-by-m70c) | after uwui's move, M6d.11 and M6d.12 |
| What draws an interface | [the last part](#the-last-part) | panels after uwui's Stage 1, games' interfaces after its Stage 2 |

A milestone of the design may change those that follow: M7.0c cuts the stage for good.

## Rules of the track

- It writes to a track's session before it touches a crate of that track: Track A works in
  `slime-app`, `slime-channel`, `slime-editor` and `slime-mcp`; Track B in `slime-app` and
  `slime-platform`.
- Its timed measures run while no other session measures or builds.
- The trial of M7.0b is never merged. Its figures are kept in [`measurements.md`](measurements.md).
- The dependencies of a trial stay on its branch; one that is kept is put to the owner with its ADR.
- A file from the web, a model or a recording among them, is downloaded with the owner's go.
- Each milestone ends with the definition of done in [`AGENTS.md`](../AGENTS.md#definition-of-done).

## The design

### M7.0a — The minutes of play

- **Done** on 2026-12-24.
- **Goal.** What each kind of game asks of the engine is written as one minute of its play, so that
  a contract that forgets a need is seen before any code. Builds nothing.
- **Crates.** None.
- **Delivers.** `docs/minutes-of-play.md`: one minute for each profile of the
  [roadmap](ROADMAP.md#1-vision), each in the same form:
  - what runs, how often, and how many of each;
  - what the player presses, and how late an answer may come;
  - what is saved, what is replayed, and what is taken back;
  - what is drawn and heard;
  - what other machines must know.

  Then one table: each question of ADR-0345 against each profile, with what the profile asks of it.
  What no stage of the roadmap serves goes to the owner. `AGENTS.md`'s list of documents gains the
  file.
- **Done when.** Every profile has its minute; no minute names a game; the table has no empty cell;
  a reviewer who has not seen how they were written looks for what three of them forget, and what
  they find is added; `scripts/check.sh docs` passes.
- **How to test.** `scripts/check.sh docs`; the reviewer's list, in the milestone's report.

### M7.0b — The trial

- **Goal.** The questions that reading cannot settle are answered by figures, on code thrown away.
- **Crates.** None kept. A branch of its own, never merged.
- **Delivers.** On one small world, on the owner's machine:
  - a car written for the trial, its tyres computed at 1 000 steps a second, on the static track of a
    physics library, the rest of the world at its usual rate; then the same car in a second, faster
    world of the library;
  - a body of jointed parts that follows a clip, is struck, and rises: animation that moves bodies
    within the step;
  - the world copied, restored, and run again over several steps within one frame, after a body was
    added since the copy;
  - what [the minutes of play](minutes-of-play.md#what-the-questions-leave-out) found missing here: a
    body whose time runs at a fifth of its neighbours', struck by a fast one, both held for some steps;
    another struck upwards and kept in the air by a pull of its own;
    one body put back and run again alone, the others where they stood at each step; loose bodies for
    the image alone, out of the world that is copied, against the same walls; a step, the
    copy and the restore again on a world of ~8 MB and on one of a million things, larger than the processor's cache;
  - the same runs on Rapier and on Jolt, on the cases that the
    [roadmap](ROADMAP.md#stage-7--runtime-systems--08) lists: free flight, walking inside a moving
    vehicle, 2D, positions in double precision;
  - one system run on every core, against the same on one thread.
- **Done when.** Each limit, for a step, a copy, a restore and eight steps run again, was written
  from the minutes of play before the runs; each question has its figure and its answer, yes or no:
  the world's hash is the same on one thread and on every core, at 40 and at 240 frames a second,
  and after a restore, or the trial says for which library and which case it is not.
- **How to test.** The trial's own runs, each repeated, their commands in the report.
- **Measured.** The time of a step, of a copy, of a restore and of eight steps run again; the
  car's cost at each rate; the memory of a copy. On the measuring machine, and pinned to 4 cores of
  it, checked through [its calibration](measurements.md#calibration-rx-9070-xt-and-ryzen-7-7800x3d)
  ([ADR-0335](adr/0335-budgets-kept-on-the-rx-6900-xt-checked-on-the-measuring-machine-through-ratios-measured-on-the-engines-own-benchmarks.md),
  [`debt.md`](debt.md)).
- **What it cannot say.** Across platforms, the hash stays unknown until CI runs it on Windows.
- **Result.** Done on 2026-12-25. Each question has its figure and its answer
  ([figures](measurements.md#m70b-the-trial-of-physics-and-of-the-worlds-copies-ryzen-7-7800x3d)); the
  code stays on the branch `m7-0b`, in `trial/`. Its times were taken on a busy machine: what stands
  near a limit is not settled.
  - The world's hash is the same on one thread and on every core, and after a restore, with Rapier and
    with Jolt, in every scene tried; at 40 and at 240 frames a second too, once each press has its step.
  - Yes with both: a car of its own code or in a faster world, a jointed body that follows a clip, is
    struck and rises, eight steps run again within a frame, 2D, a body slowed that keeps its path.
  - No with both: a large world's step on one thread and its copy; 1,000 loose bodies within their
    time; walls shared with a second world and not held twice; a body at its own speed struck by
    another; two bodies held that go on with the same bits; a loose heap that settles
    alike far from the origin; a long flight under a pull to the centimetre; single precision far from
    the origin.
  - Rapier alone fails one body run again alone, the copy of a world tried among thousands, and, in
    double precision, walking on a truck. Jolt alone loses a wheel's ray now and then.
  - Without a library, a million things pass their step. Their copy passes when it is kept up to date at
    each step and what moves lies side by side. Eight threads are 3.1 to 3.7 times faster than one,
    where four were asked.
- **What M7.0c starts from.**
  - A large world's copy. The nearest is Jolt's without the bodies that never move: a fifth over the
    limit, and more at worst. What would pass is open: spread the copy, give it fewer bodies, or keep
    the library out of it.
  - A large world's step needs several threads, whichever the library.
  - A body at its own speed keeps its path when it is stepped one step in five; a blow between two
    speeds is the engine's to work out, no library does it.
  - A press must carry its step: read when a frame falls, the same presses give another world.
  - What moves in a million things is kept side by side, or its copy misses its time. A copy that is
    kept or saved leaves the next one to catch up, several times over the limit.
  - `slime-tasks`' pool takes only work that owns its data ([`debt.md`](debt.md)): a system cannot
    borrow the world there.
  - Not tried: a person who stands on their feet, held by nothing.
  - Each library asks for care. Both size a joint's motor by the two parts that it joins, not by the
    chain that it carries; both cap a body's speed unless told otherwise. Jolt copies neither a
    body's kind of motion nor its friction nor its pull, and wants the bodies added since a copy
    removed before it is put back; its walker moves before the step; a wheel's ray must be cast again,
    or be a shape; the gyroscopic force must be asked for. Rapier's walker is not carried by a truck,
    which the engine must do; asked for contacts before the first step, it no longer moves the bodies
    already there; built with its threads, it is called from inside its pool, or a small world waits.
  - A recommendation, no more: **Jolt**. It copies a large world some 3 times faster, its own part 22 times
    smaller, and it runs a player's own body again alone within 5 cm, but for one contact in hundreds,
    where Rapier strays by up to 8 cm one time in ten. Its price: on one thread, a large step 1.7 times
    slower than Rapier's, loose bodies twice as slow and 2D three times, a lead that several threads
    shrink or turn; on the handheld's four, a large step over its limit at worst, where Rapier's passes
    by little; C++ in every build, behind a layer of some 400 lines as the trial's. No published
    binding was tried. Both put a whole world back exactly, which is what fighting games ask. Rapier,
    in Rust, is the choice if that price is too high; its copy of a large world is then the first
    thing to solve.

### M7.0c — The contracts decided

- **Goal.** What is costly to undo is decided whole before the first system, and the stage is cut.
- **Crates.** None.
- **Delivers.** Put to the owner one at a time, then recorded in ADRs:
  - the simulation's contract: each question of ADR-0345, and
    [what it leaves out](minutes-of-play.md#what-the-questions-leave-out), answered on the trial's
    figures and read against every minute of play;
  - the physics library, and what the engine keeps of its own;
  - what files hold: identities, the skeleton and the face's controls, a character as a recipe of
    parameters, the names of curves, units; which of a game's data each version migrates;
  - physics', sound's and animation's criteria in figures, for the
    [quality bar](ROADMAP.md#4-quality-bar);
  - the systems cut into milestones, below, each with its test game: every line of the roadmap's
    Stage 7 has its milestone, and `games/stylised` and `games/metroidvania` their first.
- **Done when.** The owner has validated each decision; no profile is blocked by a contract, or the
  ADR says which is and why; this file holds the stage's milestones. If
  [D1](stage-6d.md#d1--the-decisions-consolidated) is done first, these ADRs follow its topics.
- **Where it stands**, on 2026-12-25: the field surveyed, a proposal written, then attacked by two
  reviewers. All are taken; their ADRs are being written. All of them, in the order of the proposal:
  1. **decided**: the world changes in its steps, and by commands applied between two of them, alone.
     At each image, a game reads the world and sends commands, applied at once, before the image; the
     editor's edits are such commands;
  2. **decided**: each system says what it reads and writes; they run one after the other, in the order
     written, each one's loop shared between the cores, with the same result whatever their number;
  3. **decided**: the same bits on every system by default, where
     [ADR-0208](adr/0208-the-engines-promises-and-systems.md) makes it an option; its cost in time is
     measured on a quiet machine before anything rests on it, and comes back to the owner if too high;
  4. **decided**: what the player drives is drawn at the present, for the image alone, and the rest
     between its last two steps; images without limit, 60 steps a second by default, more where a game
     chooses it;
  5. the save's file, **decided**: compact, not text, in parts of one same instant (a region, a person,
     the story's facts), each read alone, written in the background, with a tool that shows it in clear;
     what a version does not know is kept and written back; today's saves are converted, the old one
     kept. Going back, **decided**: an exact copy at every step for small worlds; a large one goes back
     to a save, or shows its past by poses and speeds, and is copied exactly once a second in
     development alone;
  6. **decided**: Jolt, at a commit that holds its corrections made after 5.7.0, positions in double
     precision, in its mode of the same bits, seen by one crate alone; the car, the walker, zones, a
     body's own time and pull stay the engine's. Its own library was weighed: little to gain for a
     player, years less proven;
  7. **decided**: a list of 55 named bones, 15 of them required, that each person maps its own skeleton
     onto, keeping its own bones beside; a list for each family of creatures when a game needs it;
  8. the face, **decided**: intents (joy, anger, sadness, fear, surprise, disgust, calm, the 15 mouths of
     speech, blinking) over 61 controls named after the muscles, in which each of ARKit's 52 but the
     looks has its place; gaze apart, a point or a direction; each character maps them its own way and
     may add its own. The 61, `L/R` for each side:
     - brows: lower, pinch, raise inner, raise outer, L/R;
     - eyes: close, squint, widen, pupil, L/R;
     - nose: wrinkle, flare the nostrils, L/R;
     - cheeks: puff, suck in, raise, L/R;
     - jaw: open, forward, left, right, clench;
     - lips, L/R: smile, frown, dimple, stretch, press, raise the upper, lower the lower;
     - lips whole: close, funnel, pucker, left, right, roll and shrug, each upper and lower;
     - tongue: out, up, sideways, curl;
     - neck: tighten L/R, swallow.
     The file of a performance, **decided**: one a scene, with all its actors and the place that they
     share; each gesture hangs on a mark, a word, a contact or a pause; what a hand corrected is a
     layer apart, and a correction whose mark is gone is set aside and shown, never placed at random;
  9. **decided**, from a game's first release: saves, characters, a player's creations, choices of the
     story, car settings, key bindings, ghosts and kept races are converted for ever; a recording by
     commands is exact on the version that made it, on any system, and another version plays it with a
     warning and names the first step that differs; a generated world keeps the recipe that began it;
  10. **decided**, on a Ryzen 7 5800X, each confirmed at its system's first milestone, tightened freely,
     loosened by the owner alone:
     - physics: 1.1 ms of a large world's step, for some 900 bodies in motion on the handheld tier,
       1,500 on the modest one, 2,000 on the high one; 0.3 ms for a small world's step and copy; ten
       crates piled, awake, move by less than 1 mm; nothing passes through 10 cm of wall at 83 m/s but
       long bodies that spin; a person walks on a truck without sliding;
     - sound: 64 voices placed, of 500, for 5 % of a core; heard 20 ms at most after the step that
       made it; no gap in an hour;
     - animation: 100 characters in 1 ms of one core; a planted foot slides by less than 1 cm;
     - 2D games at 60 images a second on the minimal tier; stylised 3D at 60 on the handheld tier, 120
       on the modest one, 120 at 3840 × 2160 on the high one;
     - hair, cloth and faces: measured first, then put to the owner;
  11. **decided**: the stage's order, its first milestones written whole, the others when each starts.
- **Tried before 3 and 6**, on code thrown away, on hosted Windows, macOS on ARM, and Linux on x86-64 and
  ARM, 2026-12-25. Six scenes, on one thread and on four, 600 steps: with the platform's mathematics,
  each system ends elsewhere; with one crate's (`libm`) and vectors by plain arithmetic, every hash is
  the same on the four, by Jolt as by Rapier, in single and in double precision. With vector
  instructions, ARM parts from x86-64. Jolt 5.7.0 in double precision loses rays from 10,000 km of the
  origin; at its commit `cdd8a157201f` none is lost, nor by Rapier. Not measured: what this
  mathematics costs in time, and the large step again, which wait for a quiet machine.

## The foundations

### M7.1 — An asset kind in one place

- **Goal.** A new kind of asset, sound first, a skeleton or a clip next, is added in one place.
- **Crates.** `slime-assets`, `slime-cook`. Where the kinds are named: `slime-world`'s library, the
  benchmarks, *Hunna Wood*, `slime-render`'s tests, and `slime-editor`'s `session.rs`, agreed with
  Track A first.
- **Delivers.** One registry of importers, each naming its extensions, and the kind and the version
  of each asset that it makes; the lists written by hand today removed. An older runtime refuses an
  asset of a kind that it does not know by the kind's name, not as damaged, and loads the rest.
- **Done when.** A test adds a kind from outside the crates and cooks, lists and loads it; the
  present kinds cook to the same bytes as before; CI is green.
- **How to test.** `cargo test -p slime-assets -p slime-cook -p slime-editor`.
- **Measured.** The zone's cooking time, before and after.
- **Debt settled.** An asset kind added in five crates.
- **Decided** at its start ([ADR-0351](adr/0351-an-asset-kind-by-its-name-declared-by-its-importer.md)),
  the owner's choice of 2026-12-24: the manifest writes a kind by its name, and a program refuses
  only the asset whose kind it does not know, where this card asked for a refusal as of another
  version.
- **Result.** Done on 2026-12-24
  ([ADR-0351](adr/0351-an-asset-kind-by-its-name-declared-by-its-importer.md)):
  - A kind of asset is a name. One type of the cooker's, its *importer*, holds all that the cooker
    knows of a source: its extensions, how it cooks, and the kind, the version and the check of each
    asset that it makes. `Cooker::with` adds one from any crate.
  - The cook refuses what an importer gets wrong and would lose or mix assets: two under one ID, two
    that nothing tells apart, one that needs an asset that nothing makes. The closing review found
    these holes.
  - The runtime's reader of a kind stays with who uses it: `CookedAssets::load` takes the kind and
    the function that reads it, one for every kind.
  - `slime-cook`'s `tests/outside.rs` adds a kind from outside, cooks it, lists it and loads it, and
    opens the same directory as a program that does not know the kind.
  - The kinds of today cook to the same bytes: the zone's 172 files and the examples' 27 were
    compared with those of the cooker before. A test holds the names and the sizes of a small set.
  - The zone cooks with the same work as before
    ([figures](measurements.md#m71-an-asset-kind-in-one-place)).
  - A source file that has an ID and that no importer reads is reported as such; before, the cooker
    said that its metadata had lost its source, and advised to delete it, and the ID with it.
  - Debt left ([`debt.md`](debt.md)): a game that adds a kind compiles a cooking program of its own,
    and the engine derives no ID for the several assets that an importer from outside makes of one
    source.

### M7.2 — The simulation's host apart

- **Goal.** A game's simulation runs without a window, a GPU or uwui in its build.
- **Crates.** `slime-app`, and one that M7.0c names.
- **Delivers.** The loop that runs a simulation's steps moved out of `slime-app`, which keeps the
  window, the frames and the interface; the contract of M7.0c in its signatures; identities and
  randomness seeded, and the order of queries promised, as far as a replay needs them; what `update`
  writes and the step reads settled as M7.0c decides; a program without a window that runs a game's
  steps from recorded inputs and gives the world's hash at each step.
- **Done when.** `cargo tree` shows neither wgpu, winit nor uwui under the host; the same recording
  gives the same hashes twice on Linux, and twice on Windows, in CI; every game and example runs as
  before; CI is green.
- **How to test.** `cargo test --workspace`; `scripts/check.sh`.
- **Measured.** The time to control and a game's frame, before and after; the host's build time.
- **Debt settled.** `slime-app` always builds the GPU, the window and uwui
  ([`debt.md`](debt.md)).

### M7.3 — What agents compare and find

- **Goal.** An agent sees by itself what its change did to an image or to a time, and finds an asset
  without reading folders ([ADR-0349](adr/0349-each-system-arrives-whole-its-format-its-preview-its-tools-for-agents-and-its-check.md)).
- **Crates.** `slime-mcp`, `slime-channel`; `slime-assets` for the search.
- **Delivers.** Three tools, whose answers serve without seeing an image: two captures compared,
  where they differ and by how much; two runs' performance compared, each pass and counter, with
  what the load of the machine makes doubtful; assets searched by name, kind and metadata.
- **Done when.** An agent of any provider, through MCP's basic tools alone, finds in the session's
  test a change of one light by its place, a pass made slower, and an asset by its kind; CI is green.
- **How to test.** `cargo test -p slime-mcp`; the MCP server's session tests.
- **Measured.** The size of each answer.

## The systems, cut by M7.0c

Their order is decided; their milestones are not written until M7.0c. Each brings its format, its
preview, its tools for agents and its check
([ADR-0349](adr/0349-each-system-arrives-whole-its-format-its-preview-its-tools-for-agents-and-its-check.md));
a preview waits for uwui's Stage 1 without holding its system back.

1. `games/open-world` in *Hunna Wood*'s place, the first milestone of
   [Stage 6e](ROADMAP.md#stage-6e--the-market-measured), before any system enters a game.
2. The step: work on every core, changes deferred, randomness seeded, replays checked in CI.
3. Physics, in the engine, with "down" set by the place; a car driven in `games/open-world`, which
   becomes an official module once a second game needs it.
4. Cameras: following, first and third person changed at any moment, a cockpit.
5. Skeletons, clips and blending, with a character who walks believably; a performance played by two
   unlike heads in grey. Before anything is skinned, the ADR of the shader's three layers.
6. Sound.

Stage 6c's milestones that draw no panel, M6c.Q3 and M6c.Q4, may run beside them.

## Ideas waiting for M7.0c

From two outside reviews, kept by the owner on 2026-11-10. The very modest laptop measured on
[ADR-0216](adr/0216-light-geometry-and-the-gpus-floor.md)'s common floor before the renderer stands
on it; one memory budget for every load and renderer ([`debt.md`](debt.md)); the simulation's
parallel run tried on one case before its systems; profile-guided optimisation, and an allocator of
its own where a profile shows its cost, a buffer reused first
([ADR-0304](adr/0304-rust-1100-in-a-milestone-of-its-own-after-s1-new-crate-versions-three-days-old.md)).

## The last part

- Input's devices, wheels with force feedback among them, and several players on one machine.
- After uwui's Stage 1, which delivers the element's contract and the editor ported: the systems'
  previews that waited. After its Stage 2, focus driven by gamepads and drawing in the host's pass:
  games' interfaces, a HUD and a pause menu driven by a gamepad alone, before uwui's 1.0 freezes its
  core ([ADR-0354](adr/0354-uwuis-stages-to-its-1-0-each-ended-by-a-program-the-core-alone-frozen.md)).
- Stage 6e's tools and figures, then the stage's criteria judged against its rivals.
- The stage's audit, then 0.8.

Then [Stage 7b](ROADMAP.md#stage-7b--the-demo-in-2d), the free demo in 2D.
