- uwui's desktop host opens several windows on Wayland, X11 and Windows: `Windows::open` gives each
  a target of the interface, `App::window_closed` tells each that closes, the run ends with the
  last, and a termination signal asks the application once for every window
  (`Asked::Application`); on Windows, a new window opens beside the window in use, on its display,
  and every window draws while one is dragged (ADR-0324, ADR-0325).
- uwui removes a target (`Ui::remove_target`): its roots go, a field's typing committed, and the
  target is refused from then on; the active target and its notifications move to one left.
