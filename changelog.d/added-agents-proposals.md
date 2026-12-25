- An agent proposes a step in the editor, even one that the person only lets look: nothing of the
  level, its history, its journal nor the game played changes until the person keeps it. A bar at the
  foot of the viewports says who proposes and what it would do; *Show in the view* draws the level as
  it would be, *Now* and *Proposed* compare the two, *Keep* makes it a step of the agent's, *Refuse*
  lets it go, and the agent is told. `slime-mcp`'s `propose_step` and `read_proposal`, the channel's
  `editing/propose` and `editing/proposal` (ADR-0377).
- `uwui::tree::Element::guarded`: a part of a program's interface that no agent presses, and that takes
  no press in the half second after what it asks changed (ADR-0377).
- `slime_world::World::copy`: a copy of a world, changed apart from it (ADR-0377).
