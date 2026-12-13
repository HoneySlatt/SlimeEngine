- uwui's desktop host opens several windows on Wayland and X11: `Windows::open` gives each a target
  of the interface, `App::window_closed` tells each that closes, the run ends with the last, and a
  termination signal asks the application once for every window (`Asked::Application`); on
  Windows, it opens one window until M6d.7e1b, a second closing at once
  (ADR-0324).
- uwui removes a target (`Ui::remove_target`): its roots go, a field's typing committed, and the
  target is refused from then on; the active target and its notifications move to one left.
