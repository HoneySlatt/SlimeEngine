- A game sends commands of its own, one reflected enum held by `GameCommand`, which
  `Simulation::command` carries out between two steps (ADR-0381).
- `Arrivals`, a handle for other threads, hands a run what they made, which `Simulation::arrived`
  takes as a step begins, or while the game holds game time (ADR-0364, ADR-0381).
- `World::carry_out` applies a command without recording what would undo it: thousands of deletions in
  one frame no longer take seconds in a large world (ADR-0381).
