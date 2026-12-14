- uwui's window frame decides the window's shape, `Ui::window_shape`: margins around the window
  within its image, from the frame's tokens (`uwui::host::WINDOW_TOKENS`), which hold its shadow
  and the edges that resize it, and four rounded corners; none maximized, fullscreen, on a tiled
  side, nor in a solid frame, which `WindowFrame::solid` or `Preferences::reduced_transparency`
  asks. Everything but the frame's shadow is drawn within the window; a frame's display list draws
  the window first, `DisplayList::window`, which `uwui-render` clears with its color, its shadow in
  the margins alone (ADR-0328). The shape tells how far the edges reach into the margins,
  `WindowShape::reach`, beyond which the pointer passes through (ADR-0332).
- `uwui-render`'s canvas draws a shadow under an opaque box around the box alone
  (`CanvasShadow::covered`), and a window first, its margins written rather than laid over
  (`Canvas::draw_window`) (ADR-0328).
- `Preferences::reduced_transparency`, less transparency, which only the program sets until uwui
  reads the system's preferences (ADR-0328).
- uwui's desktop host shows the frame's shadow and rounded corners on Wayland, where uwui draws the
  bar: the window lies within margins of its surface, which takes premultiplied alpha, the
  compositor told its geometry and its input and opaque regions with each image, the pointer
  passing through the margins beyond the edges' reach. The frame is solid on an adapter that draws
  on the processor, unless `UWUI_FRAME_SHADOW=1`, and where the surface offers no alpha (ADR-0328,
  ADR-0332).
