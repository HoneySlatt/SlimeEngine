- On Windows, uwui's desktop host holds its frames while other windows cover all of its window, a
  borderless window that fills its display among them, a quarter of a second after it is covered,
  and draws again at once as it shows; nothing more runs while the application rests.
  `UWUI_COVERED_DRAWS=1` keeps a covered window drawing (ADR-0322).
