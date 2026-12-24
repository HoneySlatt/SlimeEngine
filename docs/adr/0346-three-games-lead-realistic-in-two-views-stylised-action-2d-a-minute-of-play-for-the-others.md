# 0346. Three games lead: realistic in two views, stylised action, 2D; a minute of play for the others

- Status: Accepted; supersedes in part [0207](0207-what-slimeengine-is-to-become.md) (the profiles
  that lead, and a demo before the first game sold) and
  [0219](0219-test-games-in-place-of-hunna-wood.md) (the test games, and a demo of
  the 2D one before it is sold)
- Date: 2026-12-24

## Context

- The owner means to make realistic games in 3D, stylised games in 3D and games in 2D. The
  competitive shooter led the stages; no stylised game did.
- Lists of capabilities do not show what they forget: two needs that the owner named on 2026-12-24,
  a car simulated finely and a view from a camera worn on the body, were in none.
- The first game sold comes around Stage 9b: until then no player outside the project runs a game
  made with the engine.
- A 2D game's tools, its animation, levels and particles, come at Stage 9b, after the whole 3D
  renderer.

## Decision

The owner's decisions of 2026-12-24.

**Three profiles lead the stages,** each planned and checked against them, each with a small test
game that grows only by what the stage in progress needs:

- **the realistic open world,** `games/open-world`, played in the first and in the third person,
  changed at any moment. One body and one simulation: aim comes from the input, never from the
  view; the view changes the camera and what is drawn. A camera worn on the body is a setting of the
  first person. It holds a car, simulated finely;
- **stylised action,** `games/stylised`: a party changed during fights, characters who act;
- **the game in 2D,** `games/metroidvania`, its directory renamed if its genre differs.

The competitive shooter keeps its figures in the quality bar; its test game, `games/arena`, comes with
Stage 10b, which it serves. A game may offer one view alone.

**A minute of play for every profile.** Before Stage 7's contracts are decided, one minute of play is
written for each profile: what runs and how often, what the player presses, what is saved, replayed
and drawn. The contracts are read against each. The minutes are read again when a stage is planned,
and a genre joins the profiles with its minute. New profiles join, from the genres that the owner named: a simulation of driving; games of
management and of turn-based strategy; a precise platformer whose "down" changes with the place; a
narrative whose choices branch; a game of stealth whose systems react to each other; a game of life
and making.

**A demo of the 2D game right after Stage 7,** public and free: short, finished, installed and
updated as a game sold is. Its tools come forward from Stages 9a and 9b, at Stage 7b.

**The first game sold is the 2D test game,** around Stage 9b: its code public under MIT-0, a showcase;
its whole content, levels, art, music and identity, in a private repository, the demo's too. Its
genre is decided when the demo is planned.

## Alternatives considered

- **The three profiles kept:** nothing to change, and the defects of stylised games found late.
- **Four, the shooter kept:** online play checked early, one more game to grow at each stage.
- **Turn-based as the stylised profile:** it asks mostly for menus and staging, which its minute
  covers; action asks more of animation, cameras and combat.
- **The 2D game sold right after Stage 7:** the same proof and a first income, but a whole game on a
  young engine, then to maintain. **Nothing public before Stage 9b:** errors found after years.

## Consequences

- The realistic test game needs arms, weapons and interiors seen from close, and a cockpit.
- Stage 7b delays Stage 8 and the 3D renderer.
- The shooter's own needs, latency and cheating, are checked at Stage 10b.

## Validation and reconsideration

Assumed: that the 2D tools come forward without Stage 9b's graph of materials. Another choice is
justified if a competitive online game becomes one of the owner's first.
