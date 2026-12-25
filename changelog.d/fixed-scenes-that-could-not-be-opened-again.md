- `World::write_scene` refuses a scene too large to be opened again, where it wrote it, and always finds
  a free ID, where it could search without end.
- `slime-serialize` refuses to write a document whose root has a key that starts with `$`, or that gives
  a field twice, which its reader refuses; an integer out of an unsigned type's range is said so.
