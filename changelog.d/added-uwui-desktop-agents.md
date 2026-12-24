- uwui's desktop host serves agents, behind the feature `agents` of `uwui-desktop`, off by default:
  once the person turned listening on, `UWUI_AGENTS=listen` or the program's command,
  `Windows::listen_for_agents`, a tool attaches as the person allows it at a prompt, reads and
  drives the program's interface, and waits on it, a mark on each window naming the agents attached;
  captures are refused yet. `uwui_channel::Interface` is the family that such a program serves
  (ADR-0336).
- uwui's prompt and mark have colors of their own, which a look gives by the tokens `agents_panel`,
  `agents_border`, `agents_text`, `agents_muted`, `agents_button` and `agents_button_hover`, and
  which no other rule of the program changes; `uwui::agents::consent::Person` shows them and reads
  the person's answers for a host (ADR-0336).
