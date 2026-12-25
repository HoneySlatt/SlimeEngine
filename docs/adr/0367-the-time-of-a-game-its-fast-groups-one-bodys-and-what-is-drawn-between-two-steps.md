# 0367. The time of a game: its fast groups, one body's time, and what is drawn between two steps

- Status: Accepted; supersedes in part [0079](0079-the-engines-own-world.md) (what is drawn between
  two steps)
- Date: 2026-12-25

## Context

A step lasts the same game time at every speed ([ADR-0107](0107-the-execution-model.md)), and what
moves is drawn between its last two steps (ADR-0079). The minutes of play ask more: a car simulated
hundreds of times a second, one enemy slowed while the others go on, a night that passes, and an
answer to a press within 1.5 images.

Drawn between two steps, a hero is shown up to a step late: 54 ms from the press to the image at 40
images a second, worked out, where the [quality bar](../ROADMAP.md#4-quality-bar) allows 37.5.

## Decision

**What the player drives is drawn at the present, the rest between its last two steps.** The owner's
decision of 2026-12-25. Images are not limited, whatever the count of steps.

- The present is made for the image alone: no rule reads it, and the run is the same without it.
- A person is moved on by the part of a step that has passed, in the space of what carries them: on a
  truck or in a ship, they stay where they stand.
- What the player drives or rides, with its load, is run one whole step ahead, once a step, and drawn
  between the last step and that one. In a small world, everything is.
- What passes fast beside it is drawn along its own speed, so that two cars touch where they are seen
  to touch.
- What a shock corrects glides there; it does not jump.

**One step for the whole world,** 60 a second by default. A game chooses its rate once, a whole
number; a fighting game or a shooter may choose 120 or 240. It is the same on every machine that plays
the game: a server that must do less looks at less at each step, never at longer steps.

The rest is settled by the design session:

- **A fast group runs a whole number of times in a step:** a car 16 times, 960 a second. It reads the
  world as the step finds it, meets it at numbered points and gives back its forces at the end. What
  it makes for a device, the force in a wheel, leaves as a series with its times.
- **Slow work is spread by the state,** a thing's number among groups, never by the time measured.
- **One body's own time.** A body at 0.2 of the speed adds 0.2 at each step, and moves by one whole
  step each time that the sum reaches one; it is drawn between its own two. Its timers, its sounds
  and what it threw follow it. Held, it is not moved, and keeps its speed. When two bodies of
  different times meet, each is a wall that moves for the other, and the game is told of the blow
  with both speeds in the world's time.
- **One body's own pull,** in direction and strength, from its place or from the game.
- **A duration is in seconds in a file,** turned into a whole number of steps once, by its length, at
  least one step. A tool shows both.
- **The world's hour is a value of the world,** apart from the count of steps. It may leap: a night
  slept through is a leap or is lived in steps that look at less, never twenty times the steps. What
  is due says whether it is at an hour or at a step.
- **A step may wait for the image** by a duration known from the data, so that a run without a window
  takes the same steps.
- **A machine that is late** runs 8 steps in a frame at most, and drops the rest. Where machines share
  a simulation, none is dropped: it catches up, and the others wait.
- **A step longer than a frame** may one day run beside the frames, which read the last one finished.
  The contract allows it; Stage 7 does not build it.

## Alternatives considered

- **Everything between two steps,** the most common: simple, and nothing shown that was not computed.
  But commands feel soft, and the bar is missed.
- **Everything at the present:** late nowhere. But a guess is wrong at each shock: things enter walls
  for an instant.
- **More steps a second for every game:** nothing guessed. But 240 steps cost four times 60, some
  35 % of four cores for a large world's physics alone, and a machine at 40 images a second would run
  six of them an image. A game that wants it has it.
- **One step an image, of the image's length:** no lateness. But the result follows the machine,
  against ADR-0364 and ADR-0366.

## Consequences

- Prediction needs a body run again alone, which online play needs too.
- Rotations stay in `f32`: far from the centre of something that turns, a thing placed on it would
  jump. A planet turns by its sky.
- A long orbit is computed by the game, not by the physics library.

## Validation and reconsideration

Measured in the trial: a car at 16 times a step stays within 10 cm of a much finer one; one body
slowed by whole steps gives the path that it has at full speed; a walker runs again in 1 to 12 µs.
Worked out, not measured: the 54 ms, and the hero at the present. Judged by hand at the milestone that
draws the hero.
