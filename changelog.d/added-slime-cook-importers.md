- `slime-cook`: a game or another crate adds a kind of asset without a change of the engine: it
  implements `Importer`, the extensions of its source files and what it makes of them, each asset with
  its kind and its version, and gives it to a `Cooker`, which scans, cooks and watches with it. A cook
  refuses two assets under one ID, two that nothing tells apart, and one that needs an asset that the
  sources do not make. A file with an ID that no
  importer reads is reported as such (`Problem::NoImporter`), where the cooker said that its metadata
  had lost its source (ADR-0351).
