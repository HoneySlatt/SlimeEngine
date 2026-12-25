# 0377. An agent proposes a step, shown on a copy of the world, kept whole by the person alone

- Status: Accepted; amends [0218](0218-one-core-for-agents-in-uwui.md) (previews before applying: a
  zone of the person's in uwui's core, the rest in the editor)
- Date: 2026-12-25

## Context

[ADR-0218](0218-one-core-for-agents-in-uwui.md) asks for previews before applying, and
[ADR-0343](0343-m6d9a3b-cut-in-three-an-agent-looks-or-acts-the-rest-the-starting-tools-passes-drawn-from-its-token.md)
gives agents two levels that a person chooses, *look* and *act*. An agent that looks can change
nothing, so it can only describe what it would do;
[M6d.9a3b3](../stage-6d.md#m6d9a3b3--previews-in-the-editor) lets it show it.

This is a matter of rights: whatever an agent sends, malformed, huge, many at once or while the
person works, proposing changes nothing, and no click meant for something else applies a proposal.

The editor already checks and applies a step whole ([`Editor`](../../crates/slime-editor/README.md)).
Its open gesture ([ADR-0161](0161-the-open-step-and-the-handles.md)) shows a change before it is a
step, but on the level itself. [ADR-0108](0108-what-the-world-knows-of-its-changes.md) left a copy of a
world, typed, to its first user.

## Decision

The first four are the owner's, of 2026-12-25.

**A bar at the foot of the viewports.** It says who proposes, what the editor counts of it,
*deletes 3 entities, changes 2*, then the agent's title. Its buttons are *Refuse* and *Show in the
view*, whose place the two sides *Now* and *Proposed* take once pressed; *Keep* comes only once the
viewports showed what the proposal does. Shown, the bar also says its first three changes in the
editor's own words, how many follow, and how many entities no viewport shows: a view cannot show a
name changed, or a lamp deleted behind the camera.

**A proposal follows the level.** The person edits, saves, undoes and plays as if there were none.
While they look, each change of the level tries the proposal again on the level as it is. What it
changes that is no longer as it was when proposed is said, *400 when proposed, 500 now*. If what it
does differs from what the person saw, *Keep* waits half a second again, or goes until they look
again. If the level refuses it now, the bar says why, offers *Refuse* alone, and the agent is told;
it can be kept again once the level takes it again.

**All of it, or none of it.** The commands stay numbered in their order, so that a tile of the agent's
([ADR-0375](0375-agents-spoken-to-in-the-editor-five-used-as-they-are-any-other-by-acp-the-engines-own-later.md))
can later let the person untick some.

**uwui holds the zone, the editor holds the rest.** `Element::guarded` makes an element, and what it
holds, the person's alone: no agent acts on it nor moves the focus into it, and it takes no press in
the half second after it showed, moved, asked for another answer, or its window took the focus. It
is what [a person's root](0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)
does, for a part of the program's own interface. What a proposal is, how it is shown and what the
agent is told are the editor's, in the engine's family `editing`; they move to uwui's core when a
second program needs them.

**The proposal is tried on a copy.** `World::copy` copies a world whole: its entities, components,
identities, hierarchy and scenes. The editor applies the commands to the copy by the code that
applies a step, and the viewports draw the copy in the level's place. Neither the history, nor the
journal, nor the played game knows of it. Kept, the commands are applied to the level as any step,
signed by the agent.

**Two requests, of the level *look*:** `editing/propose` and `editing/proposal`, which tells what
became of one and can wait for the answer. The family stays at version 3, which an older end reads
as before ([ADR-0278](0278-families-versioned-by-major-and-minor-tools-speaking-several-majors.md)).

**The rules, the narrower in each doubt:**

- One proposal waits for each session. A newer one takes its place, but is refused while the person
  looks at the one before.
- A proposal goes with its session and with its level. An agent lowered to *look* keeps its own.
- An editor without a window refuses proposals: nobody would answer.
- Its title, words, commands, bytes and entities are bounded, and the time that checking it takes.
  One is checked in a frame, and the agents' next edits then wait four times as long as the check
  took: checking takes a fifth of the editor's time at most, whatever agents send.
- The person alone answers, through the bar's buttons. No operation, shortcut nor command of the
  palette keeps a proposal, and the core refuses an answer whose author is not the person.
- The answer carries the number of what the bar showed: a level that changed as the button was
  pressed keeps nothing that the person did not see.

## Alternatives considered

- **Applied to the level, then undone if refused:** the played game, the journal and a save between
  the two would hold what nobody accepted.
- **The open gesture's state:** it holds back the person's edits and the agents' while it is open.
- **Asked in a person's root, as an agent's consent is:** a dialog over the window, for something to
  look at at leisure behind it.
- **Refused as soon as the level changes under it:** the person's own work would throw away what
  they mean to accept; or kept as it was, it would put old values back unseen.
- **The whole mechanism in uwui's core now:** a contract shaped by one program, the only one that has
  a document to preview.
- **A border dragged across the view, as the editor's [mock-ups](../mockups/editor/README.md) show:**
  two images at each frame; the two sides come first, the border may follow.

## Consequences

- A look costs a copy of the world at each change of the level
  ([`measurements.md`](../measurements.md#m6d9a3b3-what-a-proposal-costs)); its cost on very large
  levels is in [`debt.md`](../debt.md).
- Every field of `World` must be copied: `World::copy` names each, so that one added without a
  decision does not compile.
- `Simulation::sessions` tells an editor which agents are still there.
- Every surface that asks something of the person alone in a program on uwui uses the same zone.
