- uwui's desktop host opens its window on macOS, from macOS 15, on an AppKit layer of its own: its
  frames on the display's link, kept while the window is resized, each size drawn with the window's
  edge; the mouse and the wheel with AppKit's times; nothing at rest. The Dock's Quit asks the
  application, and as the session ends for a restart, a shutdown or a log-off, `App::stop` runs
  with the window still open, never holding the end back (ADR-0342).
