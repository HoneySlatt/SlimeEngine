- An asset's kind is a name: `AssetKind` was an enumeration, and is now a type with the engine's kinds
  as constants, `AssetKind::TEXTURE`; a game or another crate declares its own with
  `AssetKind::named`, and reads its assets with `CookedAssets::load`. A program opens cooked data that
  holds kinds it does not know and refuses those assets alone, where it refused the whole as damaged.
  The manifest's format takes version 2: cooked data is cooked again, its images reused (ADR-0351).
- `slime-cook`: `CookError::Refused` takes the place of `Scene` and `Interface`; the constants of the
  extensions and of the importers' versions are private; `Cooker::source_extension` takes the place
  of `scan::source_extension` and `scan::SOURCE_EXTENSIONS`, `ImageKind::of` that of
  `ImageKind::from_extension`. A scene file that says something wrong is refused once the other
  sources are cooked (ADR-0351).
