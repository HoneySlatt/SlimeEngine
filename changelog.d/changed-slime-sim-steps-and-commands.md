- `Simulation::update` receives the world as `&World`: a game changes it in its fixed steps, or by
  commands. `fixed_step` receives a `StepContext`, and `load` a `SimulationContext` (ADR-0364,
  ADR-0381).
- Commands are applied before the image of the frame that sent them, no longer at the start of the
  next, then the tools' requests are answered. A presentation's menus act in `Presentation::update`,
  new: a command sent there shows in the same image (ADR-0364).
- `Input` holds the values of a game's named actions, no longer its keys and mouse buttons:
  `AppConfig::controls`, a `Controls`, says which key gives what. Each step reads the input of its own
  span of time, each change with its place in the step (ADR-0381).
- `Control::refused` gives each command refused with the step that it followed and why, as `Refused`;
  `QueueFull` holds a `RunCommand` (ADR-0381).
- Game time runs at a speed from 0.01 to 100, `Control::SPEEDS`; `set_speed` refused only those not above
  zero (ADR-0381).
- `Simulation::apply` receives a `SimulationContext` (ADR-0381).
- A key struck while game time is paused or held, and that no step read, does nothing once it runs again:
  a key held stays held (ADR-0381).
- *Hunna Wood*: a rest by the fire asked while the game is paused no longer acts at once.
