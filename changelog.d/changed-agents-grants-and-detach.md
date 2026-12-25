- An agent that the person lets in looks alone unless they choose *Act*. The grants kept from before
  let their agents look: let each act again from the mark, or grant it anew. The document of a
  program's grants is at version 2, one of version 1 read and written at version 2 at its next change
  (ADR-0360).
- *Detach* holds for the rest of the program's run: neither its token, a pass nor a grant lets that
  agent in again without the person (ADR-0360).
- A grant lets in only the agent and the client that it was given to; a new one replaces theirs, and
  *Forget this agent* forgets them all (ADR-0360).
- uwui: `agents_asked`, a ninth color of the prompt and the mark, which themes give with the eight
  others: themes that lack it leave the nine to their fallbacks (ADR-0360).
- `Token::for_agent` takes the names of the agent and its client, whom alone the pass lets in
  (ADR-0360).
