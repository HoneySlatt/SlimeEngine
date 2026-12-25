# 0362. Levels of several files, each entity in a block of its own

- Status: Accepted; supersedes in part [0091](0091-scene-documents-and-placements.md) (the layout of a
  scene file), [0092](0092-a-world-written-back-as-a-scene.md) (the order of the records written, and
  the IDs that the world gives), [0112](0112-levels-saves-and-worlds-for-open-worlds.md) (what a part
  of a level is) and [0155](0155-the-editors-design.md) (how a level names its parts)
- Date: 2026-12-25

## Context

M6c.6a gives a level several files, so that several people and agents change one level at once.
[ADR-0155](0155-the-editors-design.md) asked that the layout of scene files change once, and that the
milestone start with its two risks, tried on throwaway code: writing several files whole or not at
all, and writing back text that the program does not understand. Both hold.

Layout 1 ([ADR-0091](0091-scene-documents-and-placements.md)) had faults that a merge of two branches
shows, each reproduced:

- What a file overrides of a placement was at its top, far from the placement. Moving one meant
  editing three places, and a merge joined halves.
- The versions of the types were at the file's top. One branch raised a type's version, another added
  a value of the version before: the merge was clean, and the value was read wrong, without a word.
- [ADR-0112](0112-levels-saves-and-worlds-for-open-worlds.md) made a part a scene that the level
  places. Its ID was then in the identity of its entities: moving a lamp to another file renamed it,
  and a lever in one file could not name a door in another.

The owner took eight decisions on 2026-12-25, one at a time.

## Decision

**A part is storage.** A level's file names its other files, `[parts.north]` with `scene = "north"`, a
short name of its table of assets. A part holds entities and nothing else: neither root nor parts. No
file is in an identity: a lamp is `zone/lamp 2` in whichever file holds it.

- An ID is of one entity in all the files of a level; a second is refused, and both files named. A
  merge that leaves an entity in two files is seen so.
- A file is of one level. What several levels share is a prefab.
- An entity is in the file of its parent. It names any other entity of the level as its own file's.
- The root's children come in the order of the files. No file says an order between two files.
- A table names a part, so that Stage 9b's layers can add a condition to it.

**One block for an entity.** All that a file says of an entity is under `[entities.<ID>]`:

```toml
[entities."lamp 2"]
prefab = "lamp"
parent = "yard"
former = ["lantern"]

[entities."lamp 2".changed.light.Light.Point]
intensity = 10.0
```

- `changed`, `added` and `removed` name the placement's entities by their paths from it, `.` itself.
- The versions of the types past version 1 are in the record, `versions`, and in `[root]` for the
  root's components.
- The writer keeps a block in its place, unless the order of siblings asks another, and moves as few
  as that order allows: one edit changes the lines of one entity. An entity under a placement comes
  after it, as a reader puts a prefab's children before the file's.
- Names that the writer gives to assets, and IDs, hold part of the asset's ID or six random letters, so
  that two branches seldom give one name twice.

**Former identities are in the entity's block.** `former` lists the paths that it had from the
level's root. For a placement whose inner entities had some, it is a table by their paths from it:
`"box/lid" = ["lid"]`.

- References and parents of the files, overrides, saves, what a world keeps of a scene unloaded, and
  adopted entities follow them, through as many changes as there were, prefabs' included.
- Two entities of the level's files, one that has a path and one that says it had it, are refused,
  both named. When a world makes such a pair, `World::write_scene` drops the former identity and
  reports it.
- A prefab that gains an entity never closes a level, even if a level's entity says that it had that
  path. This is set aside and reported: a save that names the path names the prefab's entity. The
  level's own files, whose author wrote both, still name theirs by it, and the writer then drops it.
- The cooker refuses such a pair in a level's files, as a merge of two branches gives; it reads no
  prefab, so those within placements wait for the game.
- Prefabs' former identities are followed where they are, not copied for each placement, and an ID
  takes at most 255 bytes, so that a small file cannot fill the memory.
- They stay as long as the entity: a shipped version's saves load in every later one
  ([ADR-0100](0100-updates-of-shipped-games.md)).

**A link to another level** will be written with a leading `/`, its whole identity, `/village/guard`.
Without one, a path starts at the level's or the prefab's root, as today. M6c.6b reads both.

**The place of an entity inside its prefab** stays its prefab's. The editor will refuse to give it
another parent or order from a level, and say why. A later key can allow it without changing files.

**A file says its layout**, `layout = 2`. A later one is refused as later. Layout 1 is still read, by
games and by the cooker; an error in it names no line. A file that does not say its layout and holds a
key of layout 2 is refused, as a merge that lost the line makes one.

Nothing converts a file unasked: `slime-cook upgrade` converts a folder, comments kept, what is written
compared with what was read, and a copy of each old file left beside it. The editor refuses a level of
layout 1 and names the command, until it proposes the conversion itself.

**The layout may still change** until M6c.6a's last part ends: its editor tries it first.

**M6c.6a is cut in three**, each of use alone: the format; the editor on several files; unknown
components kept, and prefabs followed. The merge tool of levels
([ADR-0208](0208-the-engines-promises-and-systems.md)) is a milestone of its own just after.

## Alternatives considered

- **A part's ID in its entities' identities**, as ADR-0112 had it: files resolved apart, and a part
  used twice. But links between parts cannot be written before `EntityRef`, never for a field of type
  `Entity`, and each move renames.
- **Overrides left at the file's top**: no conversion. But the faults above stay.
- **Former identities in a table of the file**: read at a glance. But two branches that each move an
  entity conflict on its neighbouring lines, and an entry outlives its entity.
- **Unmarked links as whole identities**: one form. But a prefab could not name its own door.
- **Converting at the first write**: nothing to do. But a level changes entirely in a commit that
  was to move a lamp.
- **The whole of M6c.6a in one milestone**: one change of the format. But it would be frozen before
  the editor tries it.

## Consequences

- Levels are resolved whole, all their files together.
- Merging text can still go wrong where two branches add at one place; the merge tool answers that.
- A renamed node of a glTF file has nowhere to say its former identity ([`debt.md`](../debt.md)).
- *Hunna Wood*'s zone and the examples' yard are converted. Cooked data and saves keep their formats.
