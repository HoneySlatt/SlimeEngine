# 0360. The person chooses *Look* or *Act*; a lowering kept with the grant, a detach for the run; the played game follows the editor

- Status: Accepted; supersedes in part
  [0321](0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)
  (what the prompt and the mark offer, and what a detach does),
  [0333](0333-m6d9a3a2c2-cut-in-two-grants-hashed-by-blake3-in-kdl-refuse-first-the-persons-actions-the-hosts.md)
  (what a program's grant holds, and the prompt's order) and
  [0343](0343-m6d9a3b-cut-in-three-an-agent-looks-or-acts-the-rest-the-starting-tools-passes-drawn-from-its-token.md)
  (what the person decides of a level, and whom a pass lets in)
- Date: 2026-12-25

## Context

Since ADR-0343 the program checks each request against its agent's level: *Look*, *Act*, or
*Everything*, which the person lends to no agent. The person had no way to choose it: an agent that
they let in acted. Four questions were left open, with two holes:

- A grant given by *Always allow this agent* held no level.
- An agent that the person detached came back at once by the token of the program that it started,
  or by its grant.
- A pass into the game that an editor plays named no agent. An agent lowered in the editor kept its
  level in the game, and one lowered in the game came back under another name.

In doubt, the less an agent may do, the better.

## Decision

**The prompt offers two choices beside its answers**, *Look*, chosen beforehand, and *Act*, each
said in one line. The three answers stay *Refuse*, *Allow this time* and *Always allow this agent*,
and the agent has the level chosen as the person allows it. Tab reaches the answers first, *Refuse*
before the others, then the two choices: a key pressed by habit refuses, and lets no agent act.

**The mark shows each agent's level and changes it at once**, by the same two choices beside the
agent's name, with *Detach* and *Forget this agent*. Each choice says a level, so a click made twice
gives nothing back. An agent refused for its level has *asked to act* beside its name until the
person chooses its level again, in a color of its own that every look gives (`agents_asked`); no
dialog opens. An agent at *Everything* shows as *Act*.

**The half second of the mark guards what gives a right, not what takes one away.** The person's
roots act nothing in the half second after they first show or their window takes the focus
(`PERSON_ROOT_DELAY`). In the mark, *Look*, *Detach* and *Forget this agent* wait only as it first
shows: the click that brings the window forward, from the game that an editor plays for one, takes
the right away. *Act* waits each time, and as the mark's rows change too, when another agent's may
come under the pointer. The prompt keeps the rule whole.

**What the person takes away lasts; what they give lasts for the session:**

| The person | In this run | In later runs |
|---|---|---|
| allows *this time*, at a level | this session has it | asked again |
| allows *always*, at a level | this session has it | the grant gives it back |
| chooses *Look* in the mark | every session of that agent and client, now and later, whatever lets them in | their grants let them look |
| chooses *Act* in the mark | this session; later ones too once none of the agent's looks alone | the grant as it was |
| detaches | neither the token, a pass nor a grant lets that agent in again: a program that listens asks the person, another refuses and says why | the grant as it was |
| forgets | detached, its grant gone | asked again |

A grant given anew after a detach lets the agent in again in that run. A hello that the person
allows at *Act* in the prompt acts, though the agent had been lowered before: it is their last word.
A person's choice holds by the names that the agent and its client give, as a refusal does.

**A pause, a speed or a view that an agent set stays** as the person lowers or detaches it: the
person sees it, and undoes it as their own. Its keys come up and its steps not run are dropped, as
before.

**The program's grants are at version 2**: each its hash by BLAKE3, the executable, the agent, its
client and its level, `look` or `act`. The tool's stay at version 1.

- A grant of version 1 lets its agent look: the person lets it act from the mark, or by a new grant.
  The document is written at version 2 at its next change, and none of its grants is lost.
- A level that a later version wrote lets its agent look, and its word is written back as it was
  unless the person lowers that agent.

**The tool is told its level as it attaches** (`Welcome::level`), a word that a tool from before
ignores and that a program from before leaves out. It is not told of a change: the next request
refused says so.

**A pass holds for the names of one agent and its client** (`Token::for_agent`), their versions
aside: the names are hashed with the level. The pass *for the person* names no one.

**The played game follows the editor in what is taken away.** As the person lowers, refuses, detaches
or forgets an agent in the editor, the editor asks the same of its game (`play/limit_agent`), at once
if it runs, as it starts if it is being built. The game takes that request only from the tool that
drives it for the person. What the person gives back in the editor, they give in the game at its own
mark; a game started again asks the editor afresh.

## Alternatives considered

- **A button of its own for *Act* in the prompt**: five answers in a row, one more to read at each,
  and *Always* to write twice.
- **One button in the mark**, *Let it act* or *Only look*: its meaning turns at each click, so a
  click made twice on *Only look* gives the right back.
- **A grant of version 1 that acts**, as it did: nothing for the person to do again, but a right that
  they never chose.
- ***Let it act* kept with the grant**: one click in passing would hold for every later run.
- **A grant of an unknown level refused**: the person would be asked again and lose the grant.
- **A detached agent let back by its token**: *Detach* would do nothing to an agent that attaches
  again by itself.
- **The half second for the whole mark**, as it was: with the game in front, the first click on
  *Look* in the editor did nothing, and nothing said so.
- **The played game's mark alone**: two windows to lower one agent in, and the person sees one.
- **A pass drawn anew at each level change**: a program would need to be told which passes are dead.

## Consequences

- An agent with a grant from before looks alone until the person lets it act once more.
- `uwui_agent::Decision` and `uwui::agents::consent::Consent` carry a level, `Proof` says who gave
  the secret and at which level, and a host gives the prompt's answer and the mark's choices to
  `Listener::decide`, which returns the agent that it held for.
- An agent has no way to ask for its right but to be refused; the person sees it in the mark.
- Two runs of one program share its grants' document but not their memory: a lowering made in one
  reaches the other only as it changes a grant itself, or starts again ([`debt.md`](../debt.md)).
- Names are what an agent says of itself: the token's holder comes back under another name. It is
  code that the person runs, which ADR-0321 does not guard against.
- Going back to one level costs a version of the grants' document, whose version 2 an older program
  refuses and leaves as it is.

## Validation and reconsideration

- Measured by tests: each row of the table; the documents of versions 1, 2 and a later one; a pass
  given by other names; in a headless Yuna, an agent let in to look that changes nothing until the
  person clicks *Act* in the mark, a grant that gives *Act* back in the next run, and an agent
  lowered in the editor that the played game then refuses.
- Assumed: that a person sees *asked to act* in the mark by its color, nothing moving. Agents often
  left waiting there would reopen a sign that calls.
