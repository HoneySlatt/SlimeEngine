- A level is cut in several files: its scene file names the others under `[parts]`, and each holds
  entities. No file is in an entity's identity, so an entity moved from one to another keeps its saves
  and its links, and a file links to the entities of the others. The cooker checks a level's files
  together, and `World::write_scene` writes each back (`Written::parts`). The editor does not change
  such a level yet, and refuses to open one (ADR-0362).
- An entity of a scene file says the identities that it had before, under `former`: saves, links and
  overrides made before it was renamed, or moved into a prefab, find it (ADR-0362).
- `slime-cook upgrade <directory>` converts scene files of layout 1, their comments kept, and leaves a
  copy of each beside it (ADR-0362).
