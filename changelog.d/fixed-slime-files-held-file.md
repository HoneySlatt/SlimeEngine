- A file let go (`slime_files::HeldFile`) is free at once: a program being started on another thread
  kept it held for an instant, and a level opened again then could be refused.
