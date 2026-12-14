- uwui's core for agents judges each hello by a door (`uwui_agent::Door`): a hello without the
  carrier's token or a grant asks the person where the program asks (`FromTool::Ask`), and waits for
  `ProgramSession::allow`, this time or always, the welcome then giving the tool its grant, or
  `ProgramSession::refuse_asked`, which refuses that agent and client for the rest of the run;
  `uwui_agent::Author` names the person or an agent with its client, executable and session
  (ADR-0321).
- uwui's person's roots (`RootSettings::person`): above the program's roots, out of every agent's
  reach, their elements taking no action in their first half second; with the feature `agents`, the
  prompt that asks the person whether an agent may drive the program, *Allow this time*, *Always
  allow this agent* or *Refuse*, and the mark that names the agents attached, with *Detach* and
  *Forget this agent* (`uwui::agents::consent`) (ADR-0321).
