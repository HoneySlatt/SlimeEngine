# 0330. Reflections, materials' models, motion vectors and haptics written into the roadmap

- Status: Accepted
- Date: 2026-12-14

## Context

The roadmap states goals and criteria, not techniques: each tier's way of lighting is chosen by
measure at Stage 9a
([ADR-0216](0216-light-geometry-and-the-gpus-floor.md)), and each stage's
design session surveys its field before it builds. On 2026-12-14 the roadmap was read against a
list of the techniques of current renderers, animation, sound and game feel. Most of the list is
built, named in a stage, or covered by a goal that a design session will turn into techniques.
Four needs were missing, and two of them touch decisions taken before Stage 9a:

- **Reflections.** Section 4's realism and Stage 9a name light, shadows, fog and ambient
  occlusion, but no reflection, sharp or glossy. A need that no line names can pass through a
  design session unseen.
- **Materials' models beyond the base.** Clear coat, anisotropy, sheen, transmission and thin
  film change what a surface gives the model of light. The shader's three layers are decided
  before Stage 7 (section 5); a surface's contract that does not allow them breaks when they come.
- **Motion vectors.** Temporal anti-aliasing, the upscalers, motion blur and the denoiser all read
  them. Skinned and deformed meshes need their position of the previous frame, which the shader's
  layers must be able to give.
- **Haptics.** Stage 7's input maps actions from devices, but nothing sends vibrations back.

## Decision

The owner's decision of 2026-12-14.

**The four needs are written into the roadmap, not their techniques.** Reflections join the
architecture of dynamic light, chosen by the same measure on each tier. Materials' models and
motion vectors become constraints on the shader's three layers, and lines of Stage 9a. Gamepads'
vibrations and haptics join Stage 7's input.

**No list of techniques is kept.** Each stage's design session surveys its field, as the method
asks; a list written now would age before Stage 9a.

## Alternatives considered

- **A table of coverage, every technique mapped to a stage or rejected:** nothing forgotten in
  writing, but long to keep true, and it chooses techniques before the measure of ADR-0216.
- **Nothing written, the design sessions trusted:** no cost now, but the two constraints on the
  shader's layers would arrive after their decision.

## Consequences

- The design of the shader's three layers, before Stage 7, checks that a surface can carry the
  models named and that every layer can give a previous position.
- Stage 9a's design session chooses a way of reflecting per tier, measured against the path tracer
  like the rest of the light.
- Stage 7's design of input covers output to devices.

## Validation and reconsideration

Read: the roadmap's sections 4, 5 and 7 on 2026-12-14. Assumed: that the design sessions survey
their fields as the method asks.

Proposing another decision is justified if a design session misses a need that a technique list
would have held.
