- An agent lists the actions that a program declares, and runs them by their names, in an editor, in a
  game or in an application on uwui: `list_actions` and `run_action` (`uwui_mcp::actions_family`), the
  family `actions` of uwui's core for agents (`uwui_agent::actions`), answered by
  `uwui::agents::actions`. It is told how far the action is, and which steps an undo took back, with
  their authors. The person's own actions, those that need a window in a run without one and those
  that cannot run now are refused, saying why (ADR-0386).
- An agent of the editor undoes, redoes and changes what is selected only as it saw them last: when
  the person or another agent changed them since, it reads the history again first. It copies and
  pastes on a clipboard of its own (ADR-0386).
- What an agent has a program open or focus takes nothing from a field that the person is typing in
  (ADR-0386).
