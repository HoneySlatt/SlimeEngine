- **Scene files have a new layout**, `layout = 2`, provisional until the editor writes levels of several
  files: all that a file says of an entity is under that entity's header. The overrides of a placement
  move from the file's top, `[changed."gate/light".Light]`, into its record,
  `[entities.gate.changed.light.Light]`, and the versions of the types into the records that hold
  their values. Games and the cooker still read files of layout 1, whose errors name no line; the
  editor opens them once `slime-cook upgrade` has converted them (ADR-0362).
- `World::write_scene` keeps the records of a file in their order, so that a change to an entity changes
  its lines alone, and gives new entities IDs that end with six letters or digits rather than four
  (ADR-0362).
