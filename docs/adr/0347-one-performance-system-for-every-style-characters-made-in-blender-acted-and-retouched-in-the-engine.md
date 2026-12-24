# 0347. One performance system for every style: characters made in Blender, acted and retouched in the engine

- Status: Accepted; supersedes in part
  [0209](0209-platforms-the-editor-and-agents.md) (animation corrected by hand outside the editor
  alone) and [0239](0239-content-made-outside-and-maps-in-the-editor.md) (when the skeleton and the
  face's expressions that a game's characters share are decided)
- Date: 2026-12-24

## Context

Believable characters matter most to the owner, realistic and stylised alike. The surveys of
2026-12-24 found:

- Faces generated from a voice move the lips well, the eyes and the upper face poorly. The studios
  that generate a first pass correct most of it by hand.
- Stylised faces mix bones, shapes, drawn mouths swapped in and painted shadows, with poses held;
  a system that only blends breaks them.
- Free bases exist: heads and shapes under licences that allow sale, a rig's runtime under MIT. The
  licences of the best-known commercial library of humans contradict each other.
- The voice models that are free to sell with were tried by their authors on NVIDIA cards; no figure
  on another vendor's was found.
- The skeleton and the face were to be decided at Stage 9b, after Stage 7's clips, which already name
  bones.

## Decision

The owner's decision of 2026-12-24.

**One performance system serves every style.** A *performance* holds what a character plays, in tracks
by layer: body, gestures, hands, gaze, face, secondary motion. A track holds one of three kinds of
things: values that add, choices that exclude each other, such as a drawn mouth, and events. Any
track is filled by hand, from a voice and its text, from a camera or from motion capture, and
replaced alone. What a hand corrected survives a new generation.

**The face has named controls,** by intent first, "smile" or "shock", then by anatomy. Each character
maps them to its own bones, shapes, textures, swaps and shadows. The names of other systems are
inputs to them, never the format.

**The skeleton and these controls are decided by Stage 7's design session,** before a file names them:
what every character has or maps onto, so that retargeting, faces and the track of combat work on
each without being made again. It is a structure, never a library of faces: faces come from people
captured or from artists ([ADR-0215](0215-the-engine-measured-against-the-market.md)). The way from a
person scanned or sculpted to a character is decided at Stage 9b.

**Who makes what:**

- Blender makes the character: model, sculpt, rig, and animation made from nothing. The engine's
  add-ons for Blender prepare the face's controls and the drawn shadows; they are apart from the
  engine's code, under the licence that Blender asks of its add-ons.
- The engine generates a first pass from the voice and the text.
- The editor retouches it, in the scene: gaze, brows, silences, held poses.
- The engine adds what lives by itself: blinks, breath, gaze that follows, hair, cloth and soft
  parts.

**A character is a recipe of parameters,** body, face, hair, clothes, colours, which saves and the
network carry. A *creator of characters* edits it, for players in a game and for those who fill a
world, at Stage 9b.

**In the stages:** Stage 7 ends with two unlike heads, in grey, that play one performance, one track
replaced, the corrections kept. Stage 9a brings skin, eyes, hair and stylised drawing. Stage 9b
brings the characters first, right after the chain of production that
[ADR-0220](0220-the-roadmap-reshaped-by-the-market.md) puts before all else: two of them believable, one realistic and
one stylised, judged blind.

**Voices.** Games are written and voiced in English first. A synthetic voice serves drafts; real
actors are advised for a game sold. A synthetic voice that ships needs proof that the people
recorded agreed, as every model's training data is checked (ADR-0216).

## Alternatives considered

- **A system for each style:** each made to measure, twice the work, one of them always behind.
- **All in Blender, the engine only playing:** the least to build, but no gaze that answers the
  player and nothing judged where it will be seen.
- **Depending on a commercial library of humans:** faces at once, alike from game to game, under
  licences that contradict each other.

## Consequences

- The editor gains a tool of retouching, which ADR-0209 left to Blender.
- A performance captured one day replaces tracks; the rest stays.
- The voice model is tried on the owner's AMD card before anything is built on it.

## Validation and reconsideration

Read: the licences and the authors' own limits, in published sources. Not tried: any tool, on any
machine. Another decision is justified if the trial of two heads cannot hold both styles in one
format.
