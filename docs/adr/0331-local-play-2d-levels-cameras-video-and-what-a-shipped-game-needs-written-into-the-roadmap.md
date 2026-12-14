# 0331. Local play, 2D levels, cameras, video and what a shipped game needs, written into the roadmap

- Status: Accepted
- Date: 2026-12-14

## Context

[ADR-0330](0330-reflections-materials-models-motion-vectors-and-haptics-written-into-the-roadmap.md)
wrote into the roadmap four needs of rendering and input that it missed. The same reading, done
across the whole roadmap on 2026-12-14, found needs beyond rendering that no stage names, some of
them for the profiles that lead the stages (section 1):

- **Several players on one machine.** A fighting game and a racing game are played side by side,
  and co-op games often are. Stage 7's input knows one player; the frame contract already draws
  several views.
- **Levels in 2D.** The 2D test game is one of the three that lead the stages and the first game
  sold, at Stage 9b. The roadmap gives 2D its rendering, physics and animation, but no tool to make
  its levels.
- **Cameras of play.** The realistic open world is seen in the third person. Only riding names a
  camera; a camera that follows, stays out of walls, locks on a target and blends into another is
  left to each game.
- **Devices beyond gamepads.** The racing game needs wheels with force feedback; the space opera,
  flight sticks; many games use gyroscopes.
- **Video.** Cutscenes rendered beforehand, logos and menus' backgrounds are played as video; the
  sequencer could not render a trailer to a file.
- **What a shipped game owes and offers.** A package must carry the notices of the licences of
  what it holds. Stores' achievements, mods shared through a store's workshop, a photo mode, the
  hardware tier detected at the first start and a menu of settings are expected of games of the
  class the engine aims at.

## Decision

The owner's decision of 2026-12-14.

**Each need is written into the stage that builds the system it extends:**

- Stage 7: cameras of play; wheels, flight sticks and gyroscopes; several players on one machine,
  each device given to a player, each player a view of a shared screen.
- Stage 8: mods found and installed from within a game, through a store's workshop.
- Stage 9a: the tier detected at the first start and a menu of settings; a photo mode.
- Stage 9b: tile maps painted in the editor, before the 2D game is sold; the notices of licences in
  each package; Steam's achievements and statistics; video played in games, its codecs decided
  there as a dependency put to the owner; a sequence rendered to a video file.

**The needs are written, not their designs,** as ADR-0330 does: each stage's design session
chooses how.

## Alternatives considered

- **Each need left to its stage's design session:** less written now, but the tile maps and the
  players on one machine would be found late, the first after the 2D game is planned, the second
  after Stage 7's input is designed for one player.
- **A stage of its own for games' features:** groups them, but separates each need from the system
  it extends, and adds a stage that nothing orders.

## Consequences

- Stage 7's design of input and views covers several players from its start.
- The 2D test game's levels are made in the editor, not in an outside tool.
- Video adds a dependency, decided at Stage 9b with the owner.
- Shipping a game checks that its package carries its notices.

## Validation and reconsideration

Read: the roadmap's sections 1, 5 and 7 on 2026-12-14. Assumed: that the 2D test game's genre,
decided around Stage 9b (section 5), still builds its levels from tiles.

Proposing another decision is justified if the 2D game's genre needs no tiles, or if a need here
proves to belong to the games rather than the engine.
