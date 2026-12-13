- uwui draws a window's bar where the compositor draws none, Weston and Mutter: the window's title,
  its buttons of minimizing, maximizing or restoring and closing, those that the compositor allows,
  and edges that resize it; a drag on the bar moves the window, a double click maximizes or
  restores it, a secondary click shows the compositor's menu of it. The application's roots lie
  below the bar, and a window's size stays its content's. `Ui::point_kind` tells what a point of a
  window is for the platform, in place of `Ui::covers` (ADR-0326).
