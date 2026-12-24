- On a GPU that took more than a second to draw an image, on Windows, images queued up without end:
  what the person did showed ten seconds later or more, a minimized window drew on, and a program
  took as long to close. A frame now starts only once the GPU has one image at most left to finish
  (`slime_gfx::Surface::has_room`), and the window's events and a stop never wait for the GPU
  (ADR-0344).
