# 0381. An input a named value placed in its step, a game's own commands, and the frame after a change

- Status: Accepted; supersedes in part [0378](0378-the-simulations-host-in-a-crate-of-its-own-its-queue-bounded-an-editor-a-trait-apart.md)
  (the input as keys and buttons, and `slime-sim`'s dependency on `slime-input`)
- Date: 2026-12-25

## Context

[ADR-0364](0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md) says where the
world changes, and in which order a frame runs. Building it at M7.2b1 left these to settle:

- the shape of an input that knows its place in a step, and of a look turned by a key held;
- how a game names its own commands;
- how what a thread made reaches a step;
- where a presentation's menus act, for their command to show in the image of their frame;
- what a run at rest does once something changed after its updates ran.

## Decision

**A step has a context of its own.** `StepContext` gives the step's input, its number, its length, the
game time before it, and the ways to stop the run. It gives no real time, no share of a step and no
queue: what a step must not read, or needs not, is not there to be read. `update` receives a
`SimulationContext` and the world as `&World`.

**An input is the value of a named action, a number.** A button is 0 or 1, an axis from −1 to 1, an
angle in radians.

- Who drives the host puts changes in `InputQueue`, each with how long after the last frame it came:
  `set` gives a value, `turn` a rate at which it grows on real time. An angle turned by a key held is
  one change when the key goes down and one when it goes up, not one for each image: its value at any
  moment does not depend on the images.
- As a frame begins, each change is placed by game time: a step, and a place in it from 0 to 1. A step
  reads the changes of its own span of time, no more: one that came after its end is the next step's.
  While game time stands still, a change goes to the next step, at its beginning.
- A step told `nothing_came` reads what stood before, and knows it (`Input::came`): a server tells a
  player who sent nothing from one who pressed nothing.
- Outside the steps, the input reads as it stands now, ahead of them: the camera turns with the latest
  look.
- `set_input` sets a value for what follows, as a load that puts back where the player looked.

**The keys become values by a table in the game's code.** `slime_app::Controls`, in the run's
configuration rather than in the presentation: a run without a window calls no presentation, and a
tool's keys must work there too. A key let go always reaches the table; one put down does only if
neither the interface nor the presentation took it.

**A command is the world's or the game's.** `Control::send` takes a `slime_world::Command` or a
`GameCommand`, a name with its data as reflection's value, in one queue, in order. The game's go to
`Simulation::command`, which refuses one that it does not know. `Control::refused` gives each refusal
with why, and the count of the steps that ran before it.

**A presentation's menus act in `Presentation::update`,** after the steps and before the simulation's
`update`. A command sent from `extract` or `render` waits for the next frame.

**What a thread made is handed over by a handle.** `Arrivals::send` gives a name and a value; the host
gives it to `Simulation::arrived` as a step begins, before the step. The handle refuses past 1,024 that
wait, and hands the value back.

**After a change, one frame more.** A run at rest runs another frame once a command was applied, or a
tool changed something: the updates of the frame that made the change ran before it, and follow it in
the next.

**A run does not undo.** The host carries a command out without recording what would undo it
(`World::carry_out`): many deletions in one frame no longer look, each, for who refers to what it
deletes. The editor still records, since it undoes.

## Rejected alternatives

- **Each key's state copied to every step of a frame:** simplest, but a press at the end of a long
  frame would act in its first step, and the same script would differ with the images' rate.
- **The look sent as a value at each image:** the steps would read as many different angles as there
  are images.
- **A type of the game's for its commands,** as an associated type of `Simulation`: checked by the
  compiler, but the host, the queue and the channel would each carry the type, and a recording needs a
  form that it can write. The value of reflection has one.
- **The table of keys given by the presentation:** no key would reach a run without a window.
- **Each simulation asks for the frame that it needs after a change:** every game that rests while it
  is paused would have to know of it, and forgetting it shows only at rest.

## Consequences

- A press acts in the step that covers its moment. When the frame that reads it ends within that step,
  it acts one step later than before, 1/60 s, since the step is run once its span is over.
- What a key does in a step waits for a step: while game time is paused, *Hunna Wood*'s rest by the fire
  comes with the next one.
- A program at rest draws one image more after each command or tool's change.
- `slime-sim` depends on no crate of uwui's vocabulary: `scripts/check.sh` refuses `slime-input` there
  as in the data layer.
- Named actions kept in files, changed by the player, and gamepads are M7.7's; they fill the same queue.
- Nothing uses `arrived` yet: M7.6's loads in the background will.

## Validation and reconsideration

`crates/slime-sim/tests/host.rs` checks the order, the places and the refusals; a test of *Hunna Wood*
plays one script at 40 and at 240 images a second and compares the worlds. Reconsidered if the step
more that a press may wait is felt: the step could then read what came until it runs, at the price of a
script that no longer gives the same world at every rate.
