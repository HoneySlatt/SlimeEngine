//! Who made a step of the editor's history, undid it or did it again, and when
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).

use std::time::{SystemTime, UNIX_EPOCH};

use slime_channel::{Agent, Author};

/// Who made a step, undid it or did it again, and when: what the editor's history and its journal
/// keep of each ([`Editor::apply`](crate::Editor::apply), [`Editor::done`](crate::Editor::done)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    /// The person at the editor, or an agent as its program knows it; none when it is not known,
    /// as for a step of a journal of version 1, which names no author. It is never guessed: what
    /// is not known to be the person's is not said to be.
    pub author: Option<Author>,
    /// When, in milliseconds since 1970-01-01, UTC, by the machine's clock, which may be set back
    /// between two steps; none when it is not known.
    pub at: Option<u64>,
}

impl Signature {
    /// Of an author not known, at a time not known.
    pub const UNKNOWN: Self = Self {
        author: None,
        at: None,
    };

    /// Of `author`, now.
    pub fn now(author: Option<Author>) -> Self {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since| u64::try_from(since.as_millis()).ok());
        Self { author, at }
    }

    /// Of the person at the editor, now.
    pub fn person() -> Self {
        Self::now(Some(Author::Person))
    }

    /// The agent, if an agent's.
    pub fn agent(&self) -> Option<&Agent> {
        match &self.author {
            Some(Author::Agent(agent)) => Some(agent),
            _ => None,
        }
    }

    /// The bytes of memory that it takes past its own size: its agent's names.
    pub(crate) fn heap(&self) -> usize {
        self.agent().map_or(0, |agent| {
            [&agent.agent, &agent.client]
                .map(|named| named.name.len() + named.version.len())
                .iter()
                .sum::<usize>()
                + agent.executable.as_ref().map_or(0, String::len)
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use slime_channel::{Agent, Named};

    /// The agent of the session numbered `session` that names itself `name`, as the channel gives
    /// it.
    pub(crate) fn agent(name: &str, session: u64) -> Agent {
        Agent {
            agent: Named::new(name, "1.0"),
            client: Named::new("the tests", ""),
            executable: None,
            session,
        }
    }
}
