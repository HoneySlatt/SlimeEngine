- uwui's desktop host has no clipboard on X11 before M6d.8a2, nor on macOS. A text of more than
  sixteen million characters or so is not pasted. On a Wayland desktop without a manager of the clipboard, a copy is lost as its
  program ends (ADR-0379).
