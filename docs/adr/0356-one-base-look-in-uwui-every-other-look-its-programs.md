# 0356. One base look in uwui; every other look its program's

- Status: Accepted; supersedes in part [0190](0190-uwuis-requirements.md) (the themes that uwui ships),
  [0213](0213-uwuis-reach-its-lead-its-themes-and-agents.md) (the official themes),
  [0215](0215-the-engine-measured-against-the-market.md) (the looks that `uwui new` names),
  [0220](0220-the-roadmap-reshaped-by-the-market.md) (the editor's look moved into a theme at M6d.11),
  [0222](0222-what-a-theme-is.md) (the official themes, crates of data) and
  [0226](0226-an-application-started-in-one-call-each-root-given-its-look.md) (the five looks, Plain
  among them)
- Date: 2026-12-24

## Context

uwui was to ship five looks: its own, Plain, Glass, Material 3 Expressive and Pro. Each has to draw
and test every component in every density. The owner asked whether uwui has any interest in giving
looks at all: each game and each of the owner's programs has its own.

Elsewhere, on 2026-12-24: Flutter has taken Material and Cupertino out of its SDK, whose releases they
slowed; Bevy gives games widgets without a look, and its own style to editors alone.

## Decision

The owner's decision of 2026-12-24. **uwui ships one look,** sober: light, dark and of high contrast,
in three densities, compact, comfortable and couch. It is a program's start, what CI checks contrasts,
states and sizes of text on, and enough for a small tool as it is.

**A component works without any look.** It keeps its behaviour, its focus and its meaning, and draws
only what its program gives it, the focus ring apart: what a game asks. No look is chosen in silence: a root names its look,
or names none.

**Every other look belongs to its program:**

- **the editor's, named Pro until now, to the engine.** The owner and an agent rework it together,
  from mock-ups, when the editor's panels move onto uwui's Stage 1; it is not carried over as it is;
- **Material 3 Expressive to Opium,** in a crate of its own;
- **glass stays a material of uwui's,** which any program lays on its panels: no theme named Glass.

Plain is dropped. Forced colours stay: any look gives way to the system's colours.

ADR-0222's idea of a theme, values, rules and parts, and ADR-0226's stack of them over a root's look
stand, for a program's looks as for uwui's.

## Alternatives considered

- **No look:** the smallest uwui, but the same work done again in each program, contrasts that uwui
  cannot check, and small tools ugly by default.
- **The base look and Pro:** a dense look for the editor and Magnolia, but each component drawn and
  tested once more, while Magnolia is far and may take the compact density.
- **Glass as a whole look,** at the 1.0 or for the launch: an identity shared by the owner's programs, but
  a blur costly on the Steam Deck, and nobody waits for it.

## Consequences

- About two milestones in place of seven.
- M6d.11 moves the editor's look, `uwui::look` and the feature `editor-look`, into a crate of the
  engine's; uwui's own tests and its desktop host's example, which use it, take a small style sheet of
  their own until Stage 1 brings the base look.
- How a game shows the focus its own way, the core's ring kept wherever nothing else shows it, is Stage
  1's to design.

## Validation and reconsideration

Read: the look that each program writes for itself. Another decision is justified if two programs
start to copy each other's look.
