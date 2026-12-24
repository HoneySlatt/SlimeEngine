- uwui's desktop host draws uwui's bar on Windows too, within Windows' own frame, whose borders,
  shadow and Windows 11's rounded corners stay: Windows moves, snaps and maximizes the window by
  the bar's caption, resizes it by its top edge, and uwui's buttons maximize, restore, minimize
  and close it. `uwui::host::WindowFrame::platform_frame` tells uwui's frame that the platform
  keeps a frame of its own; `uwui_windowing::Handler::point` answers what a point of the bar is
  (ADR-0334). Windows shows its Snap Layouts, Windows 11's, on the bar's button of maximizing (ADR-0339).
