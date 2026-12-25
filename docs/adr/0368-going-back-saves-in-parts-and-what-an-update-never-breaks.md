# 0368. Going back, saves in parts, and what an update never breaks

- Status: Accepted; supersedes in part [0080](0080-reflection-and-serialization.md) (saves written as
  text), [0089](0089-scenes-and-prefabs.md) and [0094](0094-the-binary-encoding-of-documents.md) (saves
  stay text), [0087](0087-the-worlds-documents.md), [0093](0093-saves-and-hot-reload-with-placements.md)
  and [0101](0101-saves-and-identities-that-never-mislead.md) (what a load does not know or cannot
  place), [0121](0121-a-game-as-a-simulation-and-a-presentation.md) (what a simulation keeps in itself),
  [0100](0100-updates-of-shipped-games.md) (what a shipped game's update keeps) and
  [0345](0345-the-engines-runtime-beside-uwuis-stages-its-design-and-a-trial-first.md) (what a recording
  holds)
- Date: 2026-12-25

## Context

- A save is a text of about 22,000 entities at most, 16 MiB
  ([`debt.md`](../debt.md)); survival and management games keep some hundreds of thousands. What a
  load does not know, it leaves out with a warning, and the next save loses it.
- Fighting games run eight steps again within an image; a development build wants to rewind.
- The trial copied a large world with Jolt in 0.8 ms at the median, 2.05 at worst, for 0.48 asked; a
  small one in 10 µs. No file holds a physics library's own state (ADR-0345).
- [ADR-0100](0100-updates-of-shipped-games.md) promises saves across a game's versions, and says
  nothing of recordings, creations or grounds made from a seed.

## Decision

The owner's decisions of 2026-12-25.

**An exact copy of a run,** physics' memory and the storages' order included, put back and run on to
the same bits:

- at every step for a small world: fighting, 2D, platform and turn-based games, and a race, its last 30
  seconds played on from any moment;
- once a second for a large one, in development alone, to rewind just before a fault.

A large game goes back in play to a save, or shows its past by the poses and what the image needs of
it. State that a step reads lives in the world, or in a system registered as state, such as physics.
CI copies, runs on, puts back and compares, over births, deaths, joints and changed settings. A sound
or a flash is an event of a step: one run again repeats none, and one whose cause is undone stops.

**A save is compact, not text, and made of parts of one same step:** a region, a person, the story's
facts. It stays a difference from the scenes, by identity
([ADR-0079](0079-the-engines-own-world.md)).

- A part is read, checked and put back alone. A part put back alone says so to the game, which decides
  what happens to what had passed between it and the others since. A part written alone, a death at
  once, follows the same rule.
- It is copied between two steps, then written in the background, whole or not at all.
- **What a version does not know, or cannot place, is kept whole and written back,** with the version
  that wrote it: a component, a field, a piece of a mod that is absent.
- Its end is marked: a save cut short is refused.
- A tool shows it as text, for people and for agents.
- A loose body's place and speed are the engine's components, saved like any other: nothing works them out
  again, so that they are never marked *driven*
  ([ADR-0124](0124-driven-components-keys-and-created-entities-in-levels.md)). Of the physics library's
  own memory, a save holds nothing.
- For the same version of the game, it holds the order of the storages and the numbers that the engine
  gives physics' bodies and joints: a machine that joins goes on as the others, all of them forgetting
  their contacts at that step. A pile may otherwise settle a hair differently after a load.
- Saves of layout 5 on are converted, the old file kept beside
  ([ADR-0288](0288-saves-migrated-from-their-layout-5-on.md)).

**What an update of a game never breaks, from its first release,** converted for ever: saves;
characters and other creations of a player; the story's choices; a car's settings; key bindings;
ghosts and races kept, which hold poses. A game keeps a fixture of each shipped version, and CI loads
them all. Before its first release, a game may make them again. Cooked data is made again.

**A recording by inputs** holds the state that it starts from, the seed, each step's inputs, the
commands, what arrived and when, the changes of speed, the settings that rules read, the image's shape,
and the world's hash at each step. A run forgets its contacts at the step where a recording
begins, since no file holds them: a command of that step, the same on every machine that runs the
simulation. It is exact on the version that made it, engine, game, content and mods, on
any system. Another version plays it with a warning, and names the first step that differs; a game may
refuse it to its players. A match to be watched for ever is turned into poses.

**A generated world keeps the generator that began it:** the generator's code, its mathematics and its
randomness are frozen by version and stay in the game.

## Alternatives considered

- **Exact copies everywhere, at all times:** one rule. But near a fifth of an image at 240 a second
  for each copy of a large world, and memory filled fast.
- **No exact copy in the engine:** less work, but a fighting game online would have to take all apart.
- **Text, its limit raised:** readable, almost nothing to do. But files many times larger and slower,
  and one fault that makes the whole unreadable.
- **A database in a file:** proven, writes what changed alone. But one more dependency to follow for
  years, for searches that a save does not make.
- **Recordings kept exact for ever:** every old version of the rules and of physics would ship in each
  game.
- **Saves alone kept:** a player loses a character or a record at an update.

## Consequences

- The largest known debts of saves end with their new file, whose milestone comes before the copy's.
- Identities, held twice as text, are made compact in memory before the copy of a run.
- A million things kept up to date for saves, each step writing what changed, waits for Stage 10a.
- A game carries the generators of its former versions.

## Validation and reconsideration

Measured in the trial, on arrays that the engine does not have: copies, put back, eight steps again.
Not measured: a copy of `slime-world`. Reconsidered if a leading game needs an exact return in a large
world: copies of what changed alone would then be weighed.
