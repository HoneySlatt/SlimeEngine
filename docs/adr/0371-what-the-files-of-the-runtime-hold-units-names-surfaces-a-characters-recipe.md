# 0371. What the files of the runtime hold: units, names, surfaces, a character's recipe

- Status: Accepted
- Date: 2026-12-25

## Context

[ADR-0345](0345-the-engines-runtime-beside-uwuis-stages-its-design-and-a-trial-first.md) asks that
identities, the names of curves and units be settled before a first file holds a bone, a body or a
curve. Bones, faces and performances are
[ADR-0370](0370-a-list-of-bones-a-faces-intents-and-controls-and-the-file-of-a-performance.md)'s, and
identities [ADR-0362](0362-levels-of-several-files.md)'s.

## Decision

Settled by the design session of 2026-12-25, told to the owner.

- **Units:** metres, kilograms, seconds, radians, newtons, decibels, hertz, candelas and lux for
  light ([ADR-0037](0037-lights-in-physical-units-and-pre-exposure.md)), and beats for music. A
  measure in another unit is turned by its importer, and an editor may show degrees.
- **Axes:** glTF's, right-handed, +Y up. A body faces +Z; a camera and a light look along −Z.
- **2D:** a game writes how many pixels make a metre, a power of two, so that a whole pixel is exact.
- **A curve names what it moves** by a type and its field, `Light.intensity`, or by a control's name, with
  the version of the type, so that the type's upgrades reach it.
- **A name once shipped is never given to another thing.** One that is replaced keeps its former names.
- **An entity is named by its identity** as in a level, `/village/guard` from another. A bone is named by
  its entity, then by the list's name, else by its own.
- **Each triangle of a shape names a surface,** wet stone or thick glass. One table of the game gives
  each surface's columns, one for each system that reads it: friction, a step's sound, what it muffles,
  whether it burns, conducts or floats. A system adds its column without a change of the shapes.
- **A character is a component of the world, not a format:** a base, numbered parameters by name, parts
  by asset, colours. Every value is written, those left as they were too, so that a new default changes
  nobody: its type asks it with a mark on its fields, which the writers of scenes and saves gain, since
  they leave out a field at its default ([ADR-0089](0089-scenes-and-prefabs.md)). It has a component's
  saves, upgrades and inspector. A name that is not known is kept and set aside. A car and its colours
  are written so too.

## Alternatives considered

- **Centimetres and degrees,** as some tools have them: every reader would turn them.
- **A material's name on a whole shape:** simpler, but a house is of wood, glass and stone.
- **A character's file with a format of its own:** what a component already has would be written again.

## Consequences

- *Hunna Wood*'s hero faces −Z today: turned when `games/open-world` receives its first person.
- A renamed node of a glTF file still has nowhere to say its former name ([`debt.md`](../debt.md)): to
  settle before a clip names one.

## Validation and reconsideration

Read in the code and against the minutes of play. The first importer of clips and the first shapes of
physics try it.
