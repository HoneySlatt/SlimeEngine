- On Windows, uwui's desktop host tells no image's time, no covered window and no resume while its
  window rests before M6d.7c3 (ADR-0317).
- On Windows, an input method's text reaches an application on uwui's desktop host as a key's
  text, without its composition, until M6d.8; a pen reaches it as the mouse, its pressure and tilt
  waiting for uwui's first stage (ADR-0318).
- On Windows, a restart or a log-off ends an application on uwui's desktop host without asking
  it to close: its unsaved work is lost, until M6d.7c3 tells the application of it.
- On Windows, closing the console that runs an application on uwui's desktop host ends it at once,
  without a clean end; Ctrl+C and Ctrl+Break ask it.
