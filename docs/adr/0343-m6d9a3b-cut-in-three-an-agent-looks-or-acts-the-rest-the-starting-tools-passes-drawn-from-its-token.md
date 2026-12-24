# 0343. M6d.9a3b cut in three; an agent looks or acts, the rest is the starting tool's; passes drawn from its token

- Status: Accepted; supersedes in part
  [0209](0209-platforms-the-editor-and-agents.md) (what an agent's rights are),
  [0333](0333-m6d9a3a2c2-cut-in-two-grants-hashed-by-blake3-in-kdl-refuse-first-the-persons-actions-the-hosts.md)
  (whom the mark leaves out) and
  [0340](0340-the-authors-of-an-editors-steps-kept-a-number-for-the-time-agents-alone-named-in-the-panel-the-log-without-values.md)
  (how the log tells the tool that drives for the person)
- Date: 2026-12-24

## Context

An agent that a program let in could ask anything of it. ADR-0209 promised rights for each agent,
"reading only, a folder, never the network", and M6d.9a3b planned them family by family.

- `interface/act` presses whatever the window offers: in the editor, its menus save, open and
  delete. A right refused on the family `editing` and left on `interface` keeps an agent from
  nothing.
- A command given by its name is any text, which nothing checks before
  [M6d.9b](../stage-6d.md#m6d9b--actions-declared-once). `play/save` and `play/load` take any path
  of the machine. `play/minimize` hides the mark that names the agent.
- `editing/played` gave an agent the played game's token whole: let into the editor by the person,
  it entered the game as the tool that started it.
- The tool that drives a program for the person, as the editor its played game, was told by an
  agent and a client of one name, which any program can give itself.

A survey of the field on the same day found that people accept nearly every request to approve that
an agent makes, so that a question asked at each act protects little; few choices, clear and taken
back at any time, serve better.

## Decision

**Three levels, each holding those before it** (`uwui_agent::Level`), the owner's choice:

| Level | What it allows | Who has it |
|---|---|---|
| *Look* | Every request that changes nothing; from M6d.9a3b3, proposing a change | An agent, as the person chooses |
| *Act* | What a person could do in the program's window: its interface, its world, its time, its keys | An agent, as the person chooses |
| *Everything* | What no window offers: a command by any name, a run saved or loaded at any path, the window minimized | The tool that started the program, by its token; never offered to the person |

**Each request says the level it asks** (`Families::asks`), by a `match` without a wildcard: a
request added without a level does not compile. A test tries each request of the engine's families
at each level, through a listener.

**The listener checks it as the program takes the request**, not as it comes: a request queued
before the person lowered the agent is refused too. The refusal has a code of its own,
`Fault::NOT_ALLOWED`, and says both levels. The log says it once for each session. A request
that the program already holds is the host's to look at again (`Listener::level`): `slime-app` refuses the
edits that wait, drops the steps not run and lets the keys go.

**The person changes an agent's level at any time** (`Decision::LookOnly`, `Decision::LetAct`).
Lowering holds for every session of that agent and client, now and for the rest of the run,
whatever lets them in, the token included; raising is for one session. The door keeps it by the
names that the agent gives, as it keeps a refusal.

**The token draws passes** (`Token::for_agent`, `Token::for_the_person`), each a hash of a purpose
keyed by the token, with BLAKE3: who holds a pass finds neither the token nor another pass. The
token itself lets an agent in at *Everything*.

- The pass *for the person* tells the tool that drives a program in the person's stead. It alone goes
  unnamed by the mark, keeps its level, and is logged at `DEBUG` (`Incoming::for_the_person`).
- The pass for an agent at a level is what `editing/played` answers: the agent has in the played
  game the level that it has in the editor.

**M6d.9a3b is cut in three**, the owner's choice, each part of use alone:

1. M6d.9a3b1, the levels, checked everywhere. Nothing changes on screen: an agent that the person
   lets in acts.
2. M6d.9a3b2, the person's choice: the prompt offers *Look*, chosen beforehand, or *Act*; the mark
   shows each agent's level and changes it; *Always* keeps it with the grant.
3. M6d.9a3b3, previews in the editor: an agent that looks proposes a change, seen in the scene, and
   the person applies it or not.

## Alternatives considered

- **Rights by family**, as planned: `interface/act` goes around them, and a person would fill a
  table of names that mean nothing to them.
- **One level more, to propose**: a third choice in the prompt, for what never changes anything
  before the person says yes. Looking holds it.
- **A folder as a right** (ADR-0209): the program does not hold the agent's files; its other tools
  reach them without it. Taken up again if a program gives files to agents.
- **A question at each act past the level**: accepted without being read, as the survey found.
- **The level checked by the MCP server**: any other client would go around it.
- **Commands by name at *Act***: the person cannot tell what a name runs, until M6d.9b declares each
  with its permission.
- **A second token for the person's tool**, given in the environment too: two secrets to carry and
  to keep, where one derives the other.

## Consequences

- An agent attached to a program loses commands by name, `save_game`, `load_game` and
  `minimize_game`. One that starts the program itself keeps them.
- `Families` asks one more function of each host. A family's version does not change: a request
  refused is an answer that tools read already.
- The mark now names an MCP client that calls itself as its server does.
- The level binds the program, not the machine: `slime-mcp`'s own tools, `start_game`, `cook` and
  `run_tests`, stay the agent's client's to allow.
- *Look* reads everything: the paths of the code's files that `interface/style` gives, the
  names of the level's files.
- An agent lowered in the editor keeps in the played game the level it had when it entered
  ([`debt.md`](../debt.md)).
- An agent that gives itself another name is another agent: the token's holder can so pass a
  lowering, as it can a refusal. It is code that the person runs, which ADR-0321 does not guard
  against.
- Until M6d.9a3b2, a person changes no level: no interface gives those decisions.

## Validation and reconsideration

- Measured by tests: each request of the engine's families at each level; each action of the
  interface's; an agent lowered while its requests wait; its return by the token; an attached agent
  refused a command by its name, a save and a minimize, in a headless Yuna.
- Assumed: that two choices are enough for the person. A program whose agents must reach a part of
  it alone would reopen rights by family, beside the levels.
