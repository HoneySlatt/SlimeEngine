- On macOS, uwui's desktop host opens several windows, each below and right of the one in use; fills
  the display, maximizes and minimizes a window that the application asks to; shows the cursor's
  shapes; and gives a Mac's usual menu bar, with Hide, Quit, Close, Minimize, Zoom and Full Screen
  (ADR-0361).
- An application on uwui's desktop host may stay open without a window on macOS
  (`App::stays_open`), and opens one again as the person clicks its icon in the Dock
  (`App::reopened`, ADR-0361).
- An application asks its window maximized or minimized (`Window::set_maximized`,
  `Window::minimize`), on every system (ADR-0361).
