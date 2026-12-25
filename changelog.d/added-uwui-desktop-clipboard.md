- uwui's desktop host copies and pastes text on Wayland and Windows, in its fields by the keys and by
  the program (`Ui::write_clipboard`, `Ui::read_clipboard`), on every Wayland compositor, GNOME's
  included (ADR-0377). `App::stop` may come up to a second after the windows closed, where the
  program just copied a text.
