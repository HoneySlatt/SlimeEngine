//! Who may drive a program: the person's consent, asked at each session or granted, and the author
//! of what a session does
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
//!
//! A hello is judged here, whoever dialled, so that every carrier judges it the same: the
//! desktop's sockets and pipes, `uwui dev`'s connection out, the web and Android later. A hello
//! that gives the carrier's token, or a grant that the person gave, is welcomed; one of an agent
//! that the person refused in this run is refused; any other waits while the program asks the
//! person, if it asks at all, and is refused if it does not.
//!
//! Once in, a session has a [`Level`], which each request asks one of
//! (`docs/adr/0343-m6d9a3b-cut-in-three-an-agent-looks-or-acts-the-rest-the-starting-tools-passes-drawn-from-its-token.md`).

use std::collections::BTreeSet;
use std::fmt;

use crate::session::{Hello, Named};

/// What a session may ask of a program, each level holding those before it: every request of every
/// family asks one, and the program refuses one past its session's
/// ([`Fault::NOT_ALLOWED`](crate::Fault::NOT_ALLOWED)).
///
/// Levels rather than rights by family: an agent that may use the interface does there whatever
/// its menus do, so that a right refused elsewhere would keep it from nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Level {
    /// It reads, and changes nothing.
    Look,
    /// It does what a person could do in the program's window.
    Act,
    /// It asks what the person lends to no agent too: a command by any name, a run saved or loaded
    /// at any path, the window that shows the mark minimized. The tool that started the program has
    /// it.
    Everything,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Look => "look",
            Self::Act => "act",
            Self::Everything => "everything",
        })
    }
}

/// Who did something to a program: the person at it, or an agent through a session.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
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

/// An agent attached, as a program's mark names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attached {
    /// The agent, with its session's number.
    pub agent: Agent,
    /// Whether a grant of the person's let it in or was given it: the mark offers to forget it.
    pub granted: bool,
}

/// What the person decided at the program's prompt or its mark, of the agent whose session has
/// this number: `uwui::agents::consent` reads it from the person's presses, and the channel's
/// listener does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Decision {
    /// *Allow this time*: welcomed for this session.
    AllowOnce(u64),
    /// *Always allow this agent*: welcomed, and given a grant that lets it in again in a later
    /// run without a prompt.
    AllowAlways(u64),
    /// *Refuse*: refused, and refused without asking for the rest of the run.
    Refuse(u64),
    /// *Detach*: let go.
    Detach(u64),
    /// *Forget this agent*: let go, and its grant forgotten.
    Forget(u64),
    /// It looks alone from now on ([`Level::Look`]), for the rest of the run, and with it the
    /// other sessions of that agent and client.
    LookOnly(u64),
    /// It acts from now on ([`Level::Act`]), or has again the level that let it in, if wider: that
    /// session alone.
    LetAct(u64),
}

/// What a hello's secret proves, as its carrier compares it with its token and its grants
/// ([`Door::admit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Proof {
    /// The token of the tool that started the program, or a pass that its carrier draws from it.
    Token,
    /// A grant that the person gave the agent by *Always allow this agent*.
    Grant,
    /// Neither: an empty secret, or one that the carrier does not know.
    Neither,
}

/// What a program's door makes of a hello ([`Door::admit`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Admission {
    /// Welcomed at once: the hello gave the carrier's token, a pass drawn from it, or a grant of the
    /// person's.
    Welcome,
    /// The person is asked; the hello waits for the answer.
    Ask,
    /// Refused, for this reason, which the answer says.
    Refuse(String),
}

/// What a program decides of each hello: whether it asks the person, the agents that the person
/// refused in this run, and those that it lets look alone.
///
/// It holds no secret: its carrier compares the hello's with its token and its grants, in a time
/// that does not depend on where they differ, and gives [`Door::admit`] what it proves
/// ([`Proof`]). One door serves all of a program's connections.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Door {
    /// Whether a hello without a token or a grant asks the person.
    asks: bool,
    /// The agents refused for the run, each by its name and its client's, their versions aside,
    /// so that a version given anew asks nothing again.
    refused: BTreeSet<(String, String)>,
    /// The agents that the person lets look alone for the run, named as those refused: one that
    /// comes back, as a tool does by its token, acts no more than it did.
    looking: BTreeSet<(String, String)>,
}

impl Door {
    /// A door that asks no one: a program that a tool started, which listens to that tool alone,
    /// or a program without a window, which has no one to ask.
    pub const fn closed() -> Self {
        Self {
            asks: false,
            refused: BTreeSet::new(),
            looking: BTreeSet::new(),
        }
    }

    /// A door that asks the person for a hello without a token or a grant: the person turned
    /// listening on.
    pub const fn asking() -> Self {
        Self {
            asks: true,
            refused: BTreeSet::new(),
            looking: BTreeSet::new(),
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

    /// What the program makes of `hello`, whose secret proves `proof`: welcomed for the token, and
    /// for a grant by a door that asks; refused for an agent and client that the person refused in
    /// this run, and by a door that asks no one, which listens to the tool that started it alone;
    /// asked otherwise.
    pub fn admit(&self, hello: &Hello, proof: Proof) -> Admission {
        if proof == Proof::Token || (proof == Proof::Grant && self.asks) {
            return Admission::Welcome;
        }
        if self.is_refused(&hello.agent, &hello.client) {
            return Admission::Refuse(
                "the person refused this agent for the rest of the program's run".to_owned(),
            );
        }
        if !self.asks {
            return Admission::Refuse(if proof == Proof::Neither && !hello.secret.is_empty() {
                "the secret is not the program's".to_owned()
            } else {
                "the program listens to no one but the tool that started it".to_owned()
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

    /// Whether the person lets `agent`, carried by `client`, look alone in this run
    /// ([`Decision::LookOnly`]): whatever lets its session in, its carrier lets it do no more.
    pub fn looks_only(&self, agent: &Named, client: &Named) -> bool {
        self.looking
            .contains(&(agent.name.clone(), client.name.clone()))
    }

    /// The person lets `agent`, carried by `client`, look alone from now on, or no longer.
    pub fn set_looks_only(&mut self, agent: &Named, client: &Named, looks: bool) {
        let names = (agent.name.clone(), client.name.clone());
        if looks {
            self.looking.insert(names);
        } else {
            self.looking.remove(&names);
        }
    }
}
