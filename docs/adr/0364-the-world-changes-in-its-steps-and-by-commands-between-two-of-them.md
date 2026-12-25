# 0364. The world changes in its steps, and by commands between two of them

- Status: Accepted; supersedes in part [0107](0107-the-execution-model.md) (the phases of a frame)
  and [0121](0121-a-game-as-a-simulation-and-a-presentation.md) (a frame's order, `update`, commands,
  the input and the look)
- Date: 2026-12-25

## Context

[ADR-0345](0345-the-engines-runtime-beside-uwuis-stages-its-design-and-a-trial-first.md) asks what
may change the world outside a fixed step, and how a press reaches a step.

- `Simulation::update` runs once a frame and may write the world. What it writes, the next step
  reads: *Hunna Wood* turns the hero's look there, on real time. A run played at 40 images a second
  and the same at 240 then differ, and a recording of steps alone replays neither.
- A command sent during a frame is applied at the start of the next: a menu that acts on the world
  shows it an image late.
- The minutes of play ask for a press's place within its step, for where the eye was at that moment,
  and for a server that knows whether nothing came or nothing was pressed.

## Decision

The owner's decision of 2026-12-25; what a command and an input hold is the design session's.

**The world changes in two places only: within a step, and by commands applied between two steps.**

A frame runs in this order:

| Phase | What runs | The world |
|---|---|---|
| 1. Input | the devices' events become the engine's named actions, each with its time | read by nothing |
| 2. Steps | the steps that game time asks: none, one or several | changed by the simulation |
| 3. The frame's logic | menus, the look, the camera, a game's own; it sends inputs and commands | read only |
| 4. Commands | those queued, in the order in which they came | changed by the host |
| 5. Transforms | what moved, computed | changed by the engine alone |
| 6. Extraction | the presentation makes what it draws and what sounds | read only |
| 7. Render and present | the image | not read |

- **`update` loses the right to write.** It receives the world as `&World`: a game that writes there
  does not compile.
- **A command acts in the image of its frame.** One sent after phase 4 waits for the next frame.
- **Commands apply while game time is paused,** between the last step run and the next.

**A command** is a named operation with its data. The engine has its own, a property set, an entity
made or destroyed; a game registers others, which may replace the whole world, as a load or a restart
does. The editor's edits, the dev overlay's, an agent's and hot reload's are commands. A refusal is
logged and handed back to who asked. Each is numbered by the step that it follows.

**What arrives from work in the background** enters at a step that the simulation chose
([ADR-0217](0217-worlds-by-density-generated-and-destroyed.md)). Played alone, that is the step at
which it is ready, which a recording notes. Machines that share a simulation fix the step when they
ask, and wait for it.

**An input** is the value of a named action, never a key.

- Where the player looks is an input, an angle and not a movement of the mouse.
- Each step receives the inputs of its span of time, each with its place in it, and the look as it
  was then: a shot leaves from where the eye was.
- A step keeps what it used. *Nothing came* is not *nothing pressed*: whoever runs the step guesses,
  and what it guessed is what is recorded.
- The image's own view turns with the latest look, without waiting for a step.

**What a step must never read,** since it differs from one machine to another: a clock; the system's
randomness; the light drawn, pixels, the sound that comes out; a tier's settings; the count of
threads. How lit a place is, or whether a door is in sight, is worked out by the simulation. A
setting that a rule reads is a value of the world, changed by a command. CI runs one recording with
two tiers' settings and compares ([ADR-0366](0366-the-same-bits-on-every-system-by-default.md)).

**A run is a value:** a world, its physics, its seed, its count of steps. A process holds several,
and they share nothing but the pool of tasks. The host that runs one is a crate of its own,
`slime-sim`, that builds without a window, a GPU or uwui.

## Alternatives considered

- **`update` kept as it is:** nothing to change, and the simplest to begin with. But a replay would
  not be trusted, faults would show on some machines alone, and each game written meanwhile would be
  taken up again.
- **Free writes, each recorded:** games change little. But recordings grow, one write forgotten
  makes the rest false, and the result still follows the machine's speed.
- **The look written in the world at each frame,** as ADR-0121 has it. It rejected a look sent as an
  input, for being a frame late and held twice; here the image reads the latest input and the step
  its own, so neither remains.
- **Commands at the start of the frame:** one phase fewer, but every menu a frame late.

## Consequences

- *Hunna Wood*, the examples and the editor's session move their writes to steps or commands, at
  M7.2b1 ([`stage-7.md`](../stage-7.md)); the editor's part is agreed with Track A.
- One rule more to learn for who writes a game; the compiler teaches it.
- What a recording holds is complete by construction
  ([ADR-0368](0368-going-back-saves-in-parts-and-what-an-update-never-breaks.md)).

## Validation and reconsideration

Read in the code: today's order (`crates/slime-app/src/host.rs`), and what *Hunna Wood* and the
editor write in `update`. Nothing was built. Reconsidered if a game shows a need to write the world
at each image that neither an input nor a command serves.
