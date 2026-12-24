# 0348. The engine, its official modules and the game

- Status: Accepted
- Date: 2026-12-24

## Context

The games aimed at ask for many systems: abilities, inventories, climbing, traffic, quests, turn
order, lobbies. [ADR-0098](0098-the-games-the-engine-aims-at.md) leaves a game's own systems to the
game, and no rule says where a system shared by several genres lives. All of it in the engine makes
every game carry what it does not use; none of it makes each game write the same things.

## Decision

The owner's decision of 2026-12-24. **Three levels:**

- **The engine** holds what touches the simulation's contract, saves, loading or the image: cameras,
  "down" set by the place, elements that react to each other, tables of data, facts of the story,
  navigation.
- **An official module** holds what several genres share and others do not need: attributes, effects
  and abilities; inventories; traversal; roads' lanes and traffic; quests; lobbies; a car simulated
  finely; flight. It is an optional crate, on the engine's public API alone, and costs nothing to a
  game that does not name it.
- **The game** holds what makes it itself: its laws, its bonds between characters, the rules of its
  fights.

**A module is born in a game.** It is written in a test game or a game sold, and leaves it as a module
when a second game or profile needs it.

**Worlds made of blocks get no module.** The engine lets a game build one: shapes and colliders made
while it runs, and saves of what changed alone.

## Alternatives considered

- **Every system in the engine:** ready at once, heavy, and often wrong for the game that needs it.
- **The engine alone:** small, the same work at each game, and little to offer others.

## Consequences

- Each new system is asked one question: which level, and which second game needs it.
- A module proves the public API, as Stage 8's plugins do.

## Validation and reconsideration

A module that only the game that bore it uses goes back to that game. The rule is weighed again if
extraction keeps breaking the first game.
