//! Who may drive a program: the person's consent, asked at each session or granted, and the author
//! of what a session does
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
//!
//! A hello is judged here, whoever dialled, so that every carrier judges it the same: the
//! desktop's sockets and pipes, `uwui dev`'s connection out, the web and Android later. A hello
//! that gives the carrier's token, or a grant that the person gave, is welcomed; one of an agent
//! that the person refused in this run is refused; any other waits while the program asks the
//! person, if it asks at all, and is refused if it does not.

use std::collections::BTreeSet;

use crate::session::{Hello, Named};

/// Who did something to a program: the person at it, or an agent through a session.
///
/// Not marked `non_exhaustive`: a program is driven by its person or by an agent, and a match on
/// both is meant to stop compiling if that ever changes.
#[allow(
    clippy::exhaustive_enums,
    reason = "the person or an agent: closed by nature (ADR-0282)"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Author {
    /// The person, through the program's own input.
    Person,
    /// An agent, through a session that the person or a token let in.
    Agent(Agent),
}

/// An agent as its program knows it: as it names itself, which nothing proves, and as the system
/// names the process that connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    /// The agent, as it names itself in its hello.
    pub agent: Named,
    /// The program that carries its requests, an MCP server, as it names itself.
    pub client: Named,
    /// The executable of the process that connected, as the system names it; none where the
    /// system names none.
    pub executable: Option<String>,
    /// The number of its session, which its carrier gives each connection that it welcomes, so
    /// that two agents of one name are told apart.
    pub session: u64,
}

/// What a program's carrier makes of a hello ([`Door::admit`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Admission {
    /// Welcomed at once: the hello gave the carrier's token, or a grant of the person's.
    Welcome,
    /// The person is asked; the hello waits for the answer.
    Ask,
    /// Refused, for this reason, which the answer says.
    Refuse(String),
}

/// What a program decides of each hello: whether it asks the person, and the agents that the
/// person refused in this run.
///
/// It holds no secret: its carrier compares the hello's with its token and its grants, in a time
/// that does not depend on where they differ, and gives [`Door::admit`] the outcome. One door
/// serves all of a program's connections.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Door {
    /// Whether a hello without a token or a grant asks the person.
    asks: bool,
    /// The agents refused for the run, each by its name and its client's, their versions aside,
    /// so that a version given anew asks nothing again.
    refused: BTreeSet<(String, String)>,
}

impl Door {
    /// A door that asks no one: a program that a tool started, which listens to that tool alone,
    /// or a program without a window, which has no one to ask.
    pub const fn closed() -> Self {
        Self {
            asks: false,
            refused: BTreeSet::new(),
        }
    }

    /// A door that asks the person for a hello without a token or a grant: the person turned
    /// listening on.
    pub const fn asking() -> Self {
        Self {
            asks: true,
            refused: BTreeSet::new(),
        }
    }

    /// Whether a hello without a token or a grant asks the person.
    pub fn asks(&self) -> bool {
        self.asks
    }

    /// Asks the person from now on, or asks no one: listening turned on or off while the program
    /// runs. The refusals of the run are kept.
    pub fn set_asks(&mut self, asks: bool) {
        self.asks = asks;
    }

    /// What the program makes of `hello`, `known` when its secret is the carrier's token or a grant
    /// of the person's: welcomed; refused, for an agent and client that the person refused in this
    /// run, or by a door that asks no one; asked otherwise.
    pub fn admit(&self, hello: &Hello, known: bool) -> Admission {
        if known {
            return Admission::Welcome;
        }
        if self.is_refused(&hello.agent, &hello.client) {
            return Admission::Refuse(
                "the person refused this agent for the rest of the program's run".to_owned(),
            );
        }
        if !self.asks {
            return Admission::Refuse(if hello.secret.is_empty() {
                "the program listens to no one but the tool that started it".to_owned()
            } else {
                "the secret is not the program's".to_owned()
            });
        }
        Admission::Ask
    }

    /// Whether the person refused `agent`, carried by `client`, in this run.
    pub fn is_refused(&self, agent: &Named, client: &Named) -> bool {
        self.refused
            .contains(&(agent.name.clone(), client.name.clone()))
    }

    /// The person refused `agent`, carried by `client`: refused without asking for the rest of the
    /// run.
    pub(crate) fn refuse(&mut self, agent: &Named, client: &Named) {
        self.refused
            .insert((agent.name.clone(), client.name.clone()));
    }
}
