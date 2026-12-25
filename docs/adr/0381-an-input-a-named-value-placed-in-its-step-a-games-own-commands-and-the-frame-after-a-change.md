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
- Game time is worked out whole from the last change of speed, never added up from the images' shares,
  whose rounding would give another count of steps at another rate.
- Game time runs at a hundredth of real time to a hundred times it (`Control::SPEEDS`): slower, a step
  would wait for seconds and what it will read with it; faster, a frame would hold hundreds of steps.
- What turns goes on turning over steps that were dropped: the step after them reads the angle of its
  own moment.
- While game time stands still, changes wait where it stands for the steps that a tool or the dev overlay
  asks. As it runs again, those that no step read are forgotten, but where they leave each action: a
  key held stays held; one struck during a pause does nothing after it.
- What a step reads holds values and places, and no time: a queue, a recording, a network or a test can
  give it.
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
`GameCommand`, in one queue, in order. A game declares its commands as one reflected enum, each variant
a command with its data; the queue holds one as reflection's plain value, which a file can hold, and
`Simulation::command` reads it back as the enum, refusing any other. `Control::refused` gives each
refusal with why, and the count of the steps that ran before it, and the log says it; a tool's change
refused is answered to the tool, which asked, and not logged.

**One door for all that changes the world between two steps:** `Host::carry_out`, for the queue's
commands and for those that a tool sends to a game, and `Host::load`. An editor's edits keep their own,
`Editing`, since its journal records them. Both `Simulation::apply` and `Simulation::command` receive
the context, so that an input follows what a command did: where a tool makes the hero look, the camera
looks in the same image.

**A presentation's menus act in `Presentation::update`,** after the steps and before the simulation's
`update`. A command sent from `extract` or `render` waits for the next frame.

**What a thread made is handed over by a handle.** `Arrivals::send` gives a name and a value; the host
gives it to `Simulation::arrived` as a step begins, before the step; or in the next frame while the game
itself holds game time, since a game that holds it until a zone arrives would else wait for ever: no step
runs then, so nothing arrives within one. The
handle refuses past 1,024 that wait, and hands the value back.

**After a change, one frame more.** A run at rest runs another frame once a command was applied, or a
tool changed something: the updates of the frame that made the change ran before it, and follow it in
the next. A tool's request wakes a hidden window for it too.

**The step that ends the run is its last,** however many steps its frame still holds.

**A run does not undo.** The host carries a command out without recording what would undo it
(`World::carry_out`): many deletions in one frame no longer look, each, for who refers to what it
deletes. The editor still records, since it undoes.

## Rejected alternatives

- **Each key's state copied to every step of a frame:** simplest, but a press at the end of a long
  frame would act in its first step, and the same script would differ with the images' rate.
- **The look sent as a value at each image:** the steps would read as many different angles as there
  are images.
- **The game's enum of commands as an associated type of `Simulation`:** no reading back, but the host,
  the queue and the channel would each carry the type.
- **A press struck during a pause kept for the step after it:** a key touched in a pause of ten minutes
  would act as the game goes on.
- **The table of keys given by the presentation:** no key would reach a run without a window.
- **Each simulation asks for the frame that it needs after a change:** every game that rests while it
  is paused would have to know of it, and forgetting it shows only at rest.

## Consequences

- A press acts in the step that covers its moment, which runs once its span is over; before, every step of
  a frame read the presses that came before it. It then acts later, as
  presses at every moment of a step, given to the host, show:

  | Images a second | Later on average | At worst |
  |---|---|---|
  | 40 | 8.4 ms | 25.0 ms |
  | 60 | 8.3 ms | 16.7 ms |
  | 240 | 2.1 ms | 16.7 ms |

  It counts in the time from a press to its image that
  [ADR-0367](0367-the-time-of-a-game-its-fast-groups-one-bodys-and-what-is-drawn-between-two-steps.md) bounds. M7.7's shown step ahead can
  read the changes that wait, and give it back.
- *Hunna Wood*'s rest by the fire acts in a step: asked while the dev overlay pauses the game, it comes
  with a step asked for then, or not at all.
- What does not follow from the inputs alone, and differs with the images: a frame longer than 8 steps,
  whose late steps are dropped; a pause, a speed or a command, which act between two frames' steps.
- A program at rest draws one image more after each command or tool's change.
- `slime-sim` depends on no crate of uwui's vocabulary: `scripts/check.sh` refuses `slime-input` there
  as in the data layer.
- Named actions kept in files, changed by the player, and gamepads are M7.7's; they fill the same queue.
- Nothing uses `arrived` yet: M7.6's loads in the background will.
- What *Hunna Wood*'s load and reload read, a save's file and the cooked data, is not in their commands: M7.2b3,
  which records commands, puts the save there, and ends a recording at a reload.

## Validation and reconsideration

`crates/slime-sim/tests/host.rs` checks the order, the places and the refusals; a test of *Hunna Wood*
plays one script at 40 images a second, at 240 and at uneven ones, at two speeds, and compares the worlds.
Reconsidered if the wait of a press is felt before M7.7: the step could then read what came until it runs,
at the price of a script that no longer gives the same world at every rate.
