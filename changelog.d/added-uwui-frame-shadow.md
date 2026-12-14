- uwui's window frame decides the window's shape, `Ui::window_shape`: margins around the window
  within its image, from the frame's tokens (`uwui::host::WINDOW_TOKENS`), which hold its shadow
  and the edges that resize it, and four rounded corners; none maximized, fullscreen, on a tiled
  side, nor in a solid frame, which `WindowFrame::solid` or `Preferences::reduced_transparency`
  asks. Everything but the frame's shadow is drawn within the window; a frame's display list draws
  the window first, `DisplayList::window`, which `uwui-render` clears with its color, its shadow in
  the margins alone. uwui's desktop host keeps the frame solid until its Wayland layer gives the
  window its margins (ADR-0327).
- `uwui-render`'s canvas draws a shadow under an opaque box around the box alone
  (`CanvasShadow::covered`), and a window first, its margins written rather than laid over
  (`Canvas::draw_window`) (ADR-0327).
- `Preferences::reduced_transparency`, less transparency, which only the program sets until uwui
  reads the system's preferences (ADR-0327).
