# 0351. An asset kind by its name, declared by its importer

- Status: Accepted; supersedes in part [0071](0071-cooked-textures.md) (the manifest)
- Date: 2026-12-24

## Context

Stage 7 brings sounds, skeletons and clips, and [ADR-0348](0348-the-engine-its-official-modules-and-the-game.md)
has official modules and games bring what is theirs. Adding a kind of asset to the pipeline of
[ADR-0069](0069-the-asset-pipeline.md) asked for changes by hand in several crates:

- The kinds were an enumeration of `slime-assets`, and the manifest wrote each as a number. An older
  program refused a whole manifest that held a new number, and said that it was damaged.
- The cooker had four lists of extensions that no test tied, and about twenty matches on the kinds. A
  file whose kind was missing from one of them went to the importer of glTF files.

Nothing decided how a kind is named across versions and crates, nor what a program does with one
that it does not know. ADR-0080 decided the same questions for the types of the world: a stable name,
and a registration written by the program, never one that a library makes by itself.

## Decision

**A kind is a name.** The engine's are bare, `texture`; a game's or another crate's start with its own
name, `hunnawood::dialogue`, as the names of types do
([ADR-0080](0080-reflection-and-serialization.md)).

**The manifest** of a directory of cooked data, version 2 of its binary format, writes the names of
the kinds once each, then lists each asset with which of them it is, its file, size, what it needs
and its source. `CookedAssets` reads it, then the files that a game asks for by ID, on the calling
thread.

**A program refuses only the asset whose kind it does not know,** the owner's choice of 2026-12-24.
It opens the manifest, lists that asset under its kind's name, and loads the rest. The error comes if
it asks for that asset, and names the kind. So a server without images or sound, the editor, a tool
and a game without a module open the same cooked data. A new kind does not change the manifest's
version.

**A kind is made in one place, its importer** (`slime_cook::Importer`): the extensions of its source
files, the version of what it makes, the kinds it cooks. A `Cooker` holds importers: `Cooker::new` the
engine's, `Cooker::with` one more, which the program that cooks gives it by hand. Two importers never
share an extension. The cooker keeps for itself the names of cooked files, their reuse and the
manifest. It refuses what would lose or mix assets: two under one ID, two that nothing tells apart, a
file's extension that the manifest does not allow, and an asset that needs one that the cook does not
make.

**The game's half is a name and a function.** `CookedAssets::load` takes a kind and what reads its
bytes. The crate that owns the kind holds both, and does not link the cooker.

**A source file that has an ID and no importer is left alone,** and reported as such: before, the
cooker said that the metadata had lost its source, and advised to delete it, and its ID with it.

## Alternatives considered

- **Names, the whole cooked data refused for one unknown kind:** the gap seen at the start of the
  program. But each program would declare every kind, those that it never loads included.
- **Numbers kept, an unknown one refused as of another version:** the smallest change. But the
  central list of numbers stays, and two crates may take the same.
- **Registration by itself, through `inventory` or `linkme`:** nothing to hand over. ADR-0080 rejected
  it for types: code that runs before `main`, and registrations that vanish when nothing links their
  crate.
- **The version of each kind's format in the manifest:** each cooked file states its own already, and
  its reader refuses another one by name.
- **An importer that names the importers it runs after:** the order would follow from what each says.
  One rule is enough today: the importers added run first, scene files last, since their tables may
  name any asset.

## Consequences

- Cooked data of before is refused as of another version, and cooked again: glTF files are imported
  again, for the records of their imports hold a manifest; images are not.
- An older game with newer cooked data starts without saying that it does not know a kind.
- A scene file that says something wrong is refused once the other sources are cooked, where it was
  refused before them. What was cooked stays, and is not cooked again.
- A scene file's table may name a document of the interface, which was refused before.
- Of several wrong sources, the first told follows the order of the importers, no longer the paths.
- `AssetKind` is no longer `Copy`, nor matched in a pattern: it is compared.
- The program `slime-cook` and the editor's own cook of missing data hold the engine's importers
  alone; a game that has a kind of its own cooks with a program of its own ([`debt.md`](../debt.md)).

## Validation and reconsideration

A test adds a kind from outside the engine's crates, then cooks, lists and loads it
(`crates/slime-cook/tests/outside.rs`). The kinds of before cook to the same bytes: the 172 files of
*Hunna Wood*'s zone and the 27 of the examples, compared on Linux with the cooker of `99ff3124`. The
order of the importers is weighed again when an importer from outside needs what another one makes.
