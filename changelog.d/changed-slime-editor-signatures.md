- `slime_editor::Editor`'s `apply`, `apply_text`, `paste`, `end_gesture`, `undo` and `redo` take the
  `Signature` of who asks, and `done` and `undone` give each step with its author (`HistoryStep`);
  `slime_app::Editing::edit` takes the author, and `apply_for` applies a tool's command for its
  agent (ADR-0340).
