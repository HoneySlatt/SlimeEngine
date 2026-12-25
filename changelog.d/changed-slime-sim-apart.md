- `slime-sim`, a new crate, runs a game's simulation without a window, a GPU or uwui in its build:
  `Simulation`, `Host`, `Input`, both times and the commands moved there from `slime-app` and
  `slime-platform`. `slime-app` gives them again, but `slime_platform::Input` is now
  `slime_app::Input`, whose `handle` is gone: who drives a host presses and releases the keys and
  buttons by `keys_mut` and `mouse_mut` (ADR-0378).
- `Host::new` takes a `HostConfig`, which `AppConfig::host` holds in place of `fixed_step`,
  `max_fixed_steps_per_frame` and `max_frame_delta`; `Host::context` and `context_mut` are `control`
  and `control_mut`. A presentation's methods still take a `Context`, which borrows from the run
  (ADR-0378).
- `Context::send` returns `Result<(), QueueFull>`: past 4,096 commands waiting for a frame, it hands
  the command back (ADR-0378).
- What only an editor's simulation answers, `edit`, `wait`, `edits_wait`, `apply_for` and
  `limit_agent`, is in a trait of its own, `slime_app::Editing`, which `run_editor` runs; `edit` and
  `wait` have no default (ADR-0378).
- In a log filtered by module, the spans `fixed_step` and `update` and the refusals of commands are
  `slime_sim`'s, no longer `slime_app`'s (ADR-0378).
