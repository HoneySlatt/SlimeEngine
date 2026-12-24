- An asset's kind is a name: `AssetKind` was an enumeration, and is now a type with the engine's kinds
  as constants, `AssetKind::TEXTURE`; a game or another crate declares its own with
  `AssetKind::named`, and reads its assets with `CookedAssets::load`. A program opens cooked data that
  holds kinds it does not know and refuses those assets alone, where it refused the whole as damaged.
  The manifest's format takes version 2: cooked data is cooked again, its images reused (ADR-0351).
  `LoadError::WrongKind` holds the two kinds, and the `what` of a `CookedError` is a `Cow`.
- `slime-cook`: `CookError::Refused` takes the place of `Scene` and `Interface`; the constants of the
  extensions and of the importers' versions are private, `scan::source_extension`,
  `scan::SOURCE_EXTENSIONS` and `ImageKind::from_extension` gone. A scene file that says something
  wrong is refused once the other sources are cooked, and its table may name a document of the
  interface (ADR-0351).
