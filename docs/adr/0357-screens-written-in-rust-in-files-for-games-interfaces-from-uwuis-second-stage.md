# 0357. Screens written in Rust; in files for games' interfaces, from uwui's second stage

- Status: Accepted; supersedes in part [0190](0190-uwuis-requirements.md) (layouts in files for every
  application), [0222](0222-what-a-theme-is.md) (a component's parts written as data),
  [0225](0225-layouts-written-in-kdl-reached-from-code-by-their-names.md) (when layouts and parts come
  in files, and for whom) and
  [0241](0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md) (when an edit keeps the rest of
  a text)
- Date: 2026-12-24

## Context

ADR-0225 gives every application two ways to write a screen, Rust or a file of KDL reloaded at once.
Read on 2026-12-24, none of the owner's programs asks for the second; games do, for menus tuned by eye
and, later, for mods and for the engine's visual editor.

Measured on benches, never on a program: a change of Rust seen in about 1.7 s, at 21,000 lines; a style
sheet's in some 50 ms; a layout's in as much.

## Decision

The owner's decision of 2026-12-24.

**Programs write their screens in Rust,** the engine's editor among them. Colours, sizes, styles,
shortcuts and docks stay in files, reloaded at once.

**Games' interfaces may be written in files from Stage 2,** with the HUD and the pause menu: ADR-0225's
format, its named elements reached from code, its slots, its commands and its reload with the state
kept. Read within limits and fuzzed, as all content from outside.

**A component's parts,** the tree of named parts that draws it, are built in Rust from Stage 1. A game
or a program replaces a component's from its own crate. They come in files when the engine's mods ask
it, before its Stage 8.

**A file written back by a tool,** its order and comments kept, waits for the engine's visual editor,
before its Stage 11.

**Stage 1 keeps the way open:** a kind of element is registered by its name, and an element can be
reached by its own.

## Alternatives considered

- **Rust alone until the engine's Stage 8:** recommended, one way to build, document and teach to
  agents. The owner chose files for games now: a menu is tuned by looking at it, again and again.
- **Both for every program,** as ADR-0225 has it: a change of structure at once everywhere, but two ways
  for each component, and nobody asks it.

## Consequences

- About four milestones more in Stage 2, estimated.
- A program's change of structure is seen in seconds, not at once. The reload of Rust is measured on
  Windows and in the engine's host in Stage 1: neither was tried.

## Validation and reconsideration

Measured: the reloads' times, on benches. Another decision is justified if the reload of Rust passes
its budget of 2 s on a real program, or if two programs ask for files.
