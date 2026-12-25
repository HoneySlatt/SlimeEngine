- `World::write_scene` refuses a scene too large to be opened again, or whose placements nest too deep or
  place the scene itself, where it wrote it, and always finds a free ID, where it could search without
  end. A placement put under an entity of its own is written under the root, and reported.
- A scene file is refused where it was misread: one that holds keys of layout 2 and does not say its
  layout, an entity whose ID is `..` or takes more than 255 bytes, the version of a type said under two
  of its names. A glTF node of such a name is known by its index.
- `slime-serialize` refuses to write a document whose root has a key that starts with `$`, or that gives
  a field twice, which its reader refuses; an integer out of an unsigned type's range is said so.
