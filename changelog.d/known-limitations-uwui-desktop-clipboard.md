- uwui's desktop host has no clipboard on macOS. A text of more than sixteen million characters or
  so is not pasted. On X11, a program on Tk does not paste a text of 400,001 to 524,289 bytes
  (ADR-0384). On a Linux desktop without a manager of the clipboard, a copy is lost as its program
  ends (ADR-0379).
