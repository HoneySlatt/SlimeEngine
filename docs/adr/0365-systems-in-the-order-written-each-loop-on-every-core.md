# 0365. Systems in the order written, each one's loop on every core

- Status: Accepted; supersedes in part [0119](0119-the-worlds-ticks-blocks-and-log.md) (a tick per operation)
- Date: 2026-12-25

## Context

[ADR-0208](0208-the-engines-promises-and-systems.md) promises a simulation on every core, in a fixed
order. [ADR-0345](0345-the-engines-runtime-beside-uwuis-stages-its-design-and-a-trial-first.md) asks
how threads reach the world beside `fixed_step(&mut World)`, how changes are deferred, and which order
a query promises.

The trial ([figures](../measurements.md#m70b-the-trial-of-physics-and-of-the-worlds-copies-ryzen-7-7800x3d))
ran one system after another, each one's loop split: 2.5 to 2.9 times faster on 4 cores, 3.1 to 3.7
on 8 threads, and the same hash whatever their count. Several systems at once were not tried.

## Decision

The owner's decision of 2026-12-25; the details under it are the design session's.

**A step is a list of systems, in the order in which the game writes them.** They run one after the
other, and each one's loop is split over the cores. The result is that of one thread.

- **A system says by its signature what it reads and what it writes.** One that takes `&mut World`
  runs alone, on one thread: a game may begin with a single one.
- **Two systems run at once only when a measure asks for it.** What they declare allows it without a
  change of a game's code.
- **A loop is cut in blocks whose size never follows the count of threads.** A sum of floating-point
  numbers is made by block, then block after block.
- **A query walks in the order of a storage,** that of the first type that it names. That order is
  part of the state: a copy keeps it, and nothing changes it while a system runs.

**What a loop cannot do at once is deferred:** creating, destroying, adding or removing a component,
changing a parent, sending a message. Each block keeps its own, and they are applied at the points
that the list of systems names, block after block, never thread after thread. An entity made so is
named there, `created/<n>`: the same when the step is run again.

**A step's order:**

1. what arrived, then the step's inputs;
2. the game's rules;
3. the poses that move or strike bodies;
4. physics, with its fast groups;
5. the rules that answer it, a blow or a fall;
6. what follows another, a rider or a thing held, from parent to child;
7. messages for the image and the sound, each with its world, its step, its entity and its name.

Faces, springs, hair and cloth that no rule reads belong to the image. A pose for nobody near is not
computed.

**The world's ticks.** A system that runs on several threads stamps all that it writes with one tick,
given as it starts. Deferred changes and single writes keep a tick each. A reader still sees each
write once. The list of the transforms to compute again is kept by block and joined in their order.

**The pool.** It runs work that borrows, joined before the borrow ends, and tasks that wait for
others. Its threads end with it. **Every queue has a bound, and says what happens there:** who asks
waits, is refused, or is told of the loss; never a silence.

**A thing that changes its grain,** a passer-by who becomes someone, a simple car that becomes the
fine one, keeps its identity, its place and its speed, and changes between two systems of one step.

## Alternatives considered

- **The engine runs at once the systems that do not meet,** as some Rust engines do: cores busier in
  a game of many small systems. But the order no longer reads in the code, and two systems whose
  order nobody wrote give a quiet fault. It stays open, since what systems declare allows it.
- **One thread, but for what a game splits itself:** the simplest, enough for a small game. But a
  large world misses its budget, and each game solves the same hard problem.
- **The rarest type leads a query,** as today: fewer entities visited. But the birth of an unrelated
  entity would change the order of a rule.

## Consequences

- A system that cannot be split leaves the other cores idle.
- `slime-world`'s queries, ticks and list of moved transforms change, and its benchmarks tell what it
  costs.
- `slime-tasks` gains borrowed work, dependencies, an end and bounds, which settles debt of the
  review of 2026-11-17.

## Validation and reconsideration

Measured: loops split over dense arrays, on code thrown away. Not measured: `slime-world` itself
split, nor a game's many small systems. If a leading game's step leaves half the cores idle, systems
at once are measured.
