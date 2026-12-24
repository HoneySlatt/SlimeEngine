- `slime-cook`: a game or another crate adds a kind of asset without a change of the engine: it
  implements `Importer`, the extensions of its source files, its version and what it makes of them,
  and gives it to a `Cooker`, which scans, cooks and watches with it. A file with an ID that no
  importer reads is reported as such (`Problem::NoImporter`), where the cooker said that its metadata
  had lost its source (ADR-0351).
