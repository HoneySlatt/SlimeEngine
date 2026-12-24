# 0352. The needs that no stage served, found by the minutes of play

- Status: Accepted
- Date: 2026-12-24

## Context

[ADR-0346](0346-three-games-lead-realistic-in-two-views-stylised-action-2d-a-minute-of-play-for-the-others.md)
asks for one minute of play for each kind of game, and that what no stage serves go to the owner. The
[minutes](../minutes-of-play.md), read against the roadmap, left five needs, and their review by a
reader who had not seen them written, three more:

- shapes made while the game runs, which
  [ADR-0348](0348-the-engine-its-official-modules-and-the-game.md) promises to worlds made of blocks
  and which no stage named;
- what players make sent to others and received from within a game, between the mods of Stage 8 and
  the levels made by players, in the horizon;
- a car's bodywork that bends, which the leading profile's crash asks for;
- the equipment of a driving simulation: several screens, a head followed, a car's state read by
  dashboards and moving seats;
- paths for thousands at once, which management, strategy, hordes and the open world's traffic share;
- a time and a pull of its own for one body, which stylised combat asks for: enemies slowed and not the
  hero, two bodies held by a blow, one struck into the air. [ADR-0107](0107-the-execution-model.md)
  left the time to Stage 7 "if a game asks for it", and the roadmap did not name it;
- the world's hour, which leaps when a player sleeps or waits: a day and a night are drawn at Stage 9a,
  schedules are followed at Stage 9b, and nothing held the hour;
- a time that players compare, which a cheat writes by hand when a run is kept as states: leaderboards
  are at Stage 10b, their proof nowhere.

## Decision

The owner's decisions of 2026-12-24, one by one. **Each need is written into the stage that serves
it:**

- **Stage 7:** colliders made, changed and removed while the game runs; a time and a pull for one body,
  tried in M7.0b before the physics library is chosen; the world's hour, apart from the count of
  steps, kept in saves, which advances at its own pace and may leap, a thing due saying whether it
  waits for an hour or for a step.
- **Stage 8:** what players make in a game, a house or a person, sent and received from within it,
  through the store's workshop that serves mods: data alone, never code, read as a file that may be
  hostile. Levels made within a shipped game stay in the horizon.
- **Stage 9a:** shapes to draw made and changed while the game runs.
- **Stage 9b:** a path asked of navigation may wait its turn, and is answered at a step that every
  machine shares.
- **Stage 10a:** bodywork that bends where a blow lands, its parts that hang then fall, felt in the
  driving and kept in saves; paths shared by thousands, with crowds and traffic.
- **Stage 10b:** a time sent to a leaderboard carries its presses and the game's build; a server
  without a window runs it again, and accepts or refuses it.
- **Horizon:** several screens for one view, the head followed, a car's state sent to the devices
  beside the machine.

As in [ADR-0350](0350-what-the-genres-ask-written-into-the-roadmap.md), the needs are written, not
their designs.

## Alternatives considered

- **Shapes made in play at Stage 10a,** with destruction: physics and the renderer would have been
  designed for shapes cooked beforehand, then taken up again.
- **Players' creations at Stage 10b,** with lobbies: later, and a second way to send files beside the
  mods'.
- **A car wholly soft,** each part a deformable body: the most faithful, a large work for one genre,
  too heavy on a modest machine with traffic around.
- **Bodywork at Stage 7,** with the car: the stage is full, and shapes that change are drawn from
  Stage 9a.
- **The driving simulation's equipment at Stage 9a:** devices to buy in order to check it, for a
  profile that does not lead.
- **Paths for thousands all at Stage 9b:** nothing there has thousands of beings to prove them.
- **A body's own time at Stage 9b,** with the stops of blows: physics would be chosen long before, and
  perhaps chosen again.
- **The world's hour at Stage 9a,** with the day and the night, or left to each game: saves' format
  would be fixed before it, or light, schedules and crops would each read their own.
- **Times proven in the horizon, or by each game:** Stage 10b's leaderboards full of false times, or
  the same check written at each game.

## Consequences

- Stage 7's contract of physics is read against colliders made in play, and its cars against bodywork
  that will bend.
- A car stays whole until Stage 10a. Strategy and management wait for it too.
- A time compared asks for the same bits on the player's system and on the server, and for a server that
  keeps each build of the game.
- M7.0b tries one body slower than its neighbours.
- Nothing built before blocks what the horizon holds.

## Validation and reconsideration

Each absence was found by searching the roadmap and the ADRs at `99ff3124`. A need moves when a
leading profile asks for it sooner.
