- **Breaking.** A program declares its actions once (`uwui::declaration`): a name, a label, a
  description, a family, typed parameters, whether agents may run it and whether it can be undone.
  `Ui::set_actions` gives them to its interface, whose shortcuts, palette, menus and buttons run
  them (`Element::runs`, `Ui::menu_item_for`), and the program reads `ActionKind::Run`, in place of
  `ActionKind::Command`. An action is the person's alone until it is declared for agents: no agent
  runs it, by its name, by what shows it, nor by the person's next key. `Ui::set_unavailable` greys
  what runs an action that cannot run now. `Ui::set_gestures` names what the buttons of the mouse
  do. A table of shortcuts that names neither an action nor a gesture is refused.
  `PaletteCommand` goes: `Ui::open_palette` lists the declared actions, `Ui::open_palette_of` a list
  of its caller's, and a notification's buttons run actions (ADR-0381).
- The editor's operations are declared so (`slime_editor::actions`): *Undo* and *Redo* are greyed
  while nothing is to undo or to do again, and *Repeat the last operation* repeats the last step of
  who asks it, never an agent's for the person.
- **Breaking.** An agent's command by its name (`interface/act`) is refused unless the program
  declares it for agents.
