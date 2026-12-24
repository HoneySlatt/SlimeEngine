# 0350. What the genres ask, written into the roadmap

- Status: Accepted
- Date: 2026-12-24

## Context

The owner asks that every genre be possible, and that nothing block a game or be redone once games
start. On 2026-12-24 the roadmap, the ADRs and the code were read against surveys of about thirty
genres. The searches found needs that no stage names, or names too late. The profiles that lead are
[ADR-0346](0346-three-games-lead-realistic-in-two-views-stylised-action-2d-a-minute-of-play-for-the-others.md)'s,
the characters [ADR-0347](0347-one-performance-system-for-every-style-characters-made-in-blender-acted-and-retouched-in-the-engine.md)'s,
the level of each system [ADR-0348](0348-the-engine-its-official-modules-and-the-game.md)'s.

## Decision

The owner's decisions of 2026-12-24: the needs written now, each at its stage, and the creator of
characters with the characters. The words of each line are the design session's, and its stage's
design may change them. **Each need is written into the stage that serves it:**

- **Stage 7:** a car whole, tyres, engine and gearbox, simulated faster than its world; the first and
  the third person, changed while playing; "down" set by the place; the game taken back exactly to a
  past step, for a fighting game's late inputs or a turn undone; springs for hair, clothes and soft
  parts; inputs forgiven, a jump a little late, a blow a little early; music that follows the action
  and its beat; several saves; a skeleton and a face's controls.
- **Stage 7b, the demo in 2D:** animated images, levels in 2D with tiles that choose themselves,
  2D lights, depth by layers, simple particles, packages, updates.
- **Stage 9a:** a camera's lens and sensor, those of a camera worn on the body among them; surfaces
  painted, soiled or washed in play; views drawn in the world, mirrors and screens; how lit a place
  is, readable by the AI; textures cooked in a format that phones read.
- **Stage 9b:** the characters first after the chain of production, with the creator of characters;
  abilities, effects and inventories; climbing, swimming, gliding and grappling; animations that two
  characters play together; stories that branch, every branch checked reachable; tables of data
  edited in the editor.
- **Stage 10a:** roads with lanes, junctions and lights, for traffic; fire, water, wind and
  electricity that react to each other; animals; a million things simulated and saved, from Stage 7's
  contract; a cell's address and source that suppose neither a flat grid nor a local file.
- **Stage 10b:** lobbies, invitations and leaderboards; a game watched, live or again; one step replayed
  when an input comes late; orders alone sent for thousands of units.
- **Horizon:** flight computed from a craft's shape; a whole planet streamed; the servers of a
  massively multiplayer game; players who make levels within a shipped game, beyond mods; a player's
  voice as an input; clips recorded in play.

**The needs are written, not their designs:** each stage's design session chooses how, as
[ADR-0330](0330-reflections-materials-models-motion-vectors-and-haptics-written-into-the-roadmap.md)
has it. A stage builds nothing ahead for another.

**Phones stay possible, without being aimed at:** besides the textures, one phone is measured when
Stage 9a fixes the GPU's floor, and a game suspended, or its surface lost, is a normal state from
Stage 7.

## Alternatives considered

- **Each need left to its stage's design session:** a shorter roadmap, and needs found late, as these
  were.
- **The creator of characters in the horizon,** since no leading profile asks for it: too late, the
  owner answers, for what so many games offer, and useful to those who fill a world.

## Consequences

- Stage 7 grows; its plan cuts it.
- What the horizon holds must not be blocked: the contracts of Stage 7 and the cells of Stage 10a are
  read against it.

## Validation and reconsideration

Reviewed: the roadmap, the ADRs and the code at `bd2f3c1a`, each absence by a search. A need moves when
a leading profile asks for it sooner.
