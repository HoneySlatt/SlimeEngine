//! Both ends of a session: the program's, which answers, and the tool's, which asks.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::CORE_VERSION;
use crate::consent::{Admission, Door, Level, Proof};
use crate::error::AgentError;
use crate::message::{Fault, Frame, Limits, MAX_EXACT_INTEGER, Message, encode};

/// The core's own method: the first message of a connection.
pub const HELLO: &str = "hello";

/// The core's own event, from the tool: it gives up the request whose number it names,
/// `{"id": 12}`. The program answers that request still, once: with its result if it had changed
/// something, with [`Fault::CANCELLED`] if it had not, and then never does it. A cancel of a
/// request already answered, or of none, is ignored
/// (`docs/adr/0250-requests-in-flight-in-any-order-cancelled-with-an-answer-bounded-in-the-core-events-by-subscription.md`).
pub const CANCEL: &str = "cancel";

/// The core's own request, from the tool: it subscribes to the events that it names,
/// `{"events": ["play/time"]}`, each `family/name` of a family served that declares it
/// ([`Welcome::events`]), and is answered `{}`. Each event tells a state: its current value comes
/// as an event after the answer, then each change. A newer value replaces one that its carrier has
/// not yet handed to the connection, so that a tool that reads slowly holds at most one of each
/// event. A second subscription to an event sends its current value again
/// (`docs/adr/0254-events-declared-in-the-welcome-replaced-in-the-carrier-published-at-the-frames-end.md`).
pub const SUBSCRIBE: &str = "subscribe";

/// The core's own request, from the tool: it ends its subscriptions to the events that it names,
/// as [`SUBSCRIBE`] names them, and is answered `{}`; none of them comes after the answer. A name
/// not subscribed is ignored.
pub const UNSUBSCRIBE: &str = "unsubscribe";

/// The parameters of a [`CANCEL`]: the request given up, by its number.
#[derive(Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct Cancel {
    /// The request's number.
    id: u64,
}

/// The parameters of a [`SUBSCRIBE`] or an [`UNSUBSCRIBE`]: the events, each `family/name`. The
/// program reads them by hand, to say what is wrong with each name
/// ([`ProgramSession::events_named`]).
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct Subscription<'a> {
    /// The events.
    events: &'a [&'a str],
}

/// How many requests a connection may have in flight, sent and not yet answered, and how many
/// bytes of their lines: the program states it in its welcome, the tool waits for an answer
/// rather than pass it, and the program answers a request past it with [`Fault::BUSY`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InFlight {
    /// The most requests.
    pub requests: usize,
    /// The most bytes of their lines, their ends not counted ([`Frame::line`]).
    pub bytes: usize,
}

impl InFlight {
    /// 16 requests, and 1 MiB of their lines: a tool that carries an agent's calls side by side
    /// keeps a few in flight; the bytes bound what the program holds of a connection's requests
    /// while it parses them and until it answers.
    pub const DEFAULT: Self = Self {
        requests: 16,
        bytes: 1 << 20,
    };
}

/// Who or what, as it says it is: a name and a version, which nothing proves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Named {
    /// Its name, `claude-code`.
    pub name: String,
    /// Its version, as it writes it; empty when it gives none.
    pub version: String,
}

impl Named {
    /// `name`, at `version`.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
        }
    }
}

impl fmt::Display for Named {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.version.is_empty() {
            f.write_str(&self.name)
        } else {
            write!(f, "{} {}", self.name, self.version)
        }
    }
}

/// A family of requests and events, `play`, and the version of it that an end speaks: a program
/// serves each family at one version, and a tool asks for each at one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Family {
    /// Its name, which its methods begin with: `play` for `play/pause`.
    pub name: String,
    /// Its version, raised at each change of its messages that an older end would misread: one
    /// that removes or changes a field, or adds one to a request, which its description's test
    /// tells ([`description`](crate::description)).
    pub version: u32,
}

impl Family {
    /// The family `name`, at `version`.
    pub fn new(name: impl Into<String>, version: u32) -> Self {
        Self {
            name: name.into(),
            version,
        }
    }
}

/// A connection's first message: the core's version, the agent as it names itself, the program
/// that carries it, the secret that the carrier asks for, the families that it speaks, and how
/// large a message it reads. Its `Debug` form hides the secret.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Hello {
    /// [`CORE_VERSION`] of the tool.
    pub core: u32,
    /// The agent, as it names itself.
    pub agent: Named,
    /// The program that carries the agent's requests, an MCP server.
    pub client: Named,
    /// What the carrier asks of each connection: the token of the tool that started the program or
    /// a pass drawn from it, or the grant that the person gave the agent ([`Welcome::grant`]); empty for neither, which
    /// asks the person where the program asks ([`Door`]).
    pub secret: String,
    /// The families that the tool speaks, each at its version.
    pub families: Vec<Family>,
    /// How large an answer's line, and the bytes after it, the tool reads: the program answers
    /// one larger with [`Fault::TOO_LARGE`] in its place.
    pub limits: Limits,
}

impl fmt::Debug for Hello {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hello")
            .field("core", &self.core)
            .field("agent", &self.agent)
            .field("client", &self.client)
            .field("secret", &"hidden")
            .field("families", &self.families)
            .field("limits", &self.limits)
            .finish()
    }
}

/// The program's answer to a hello it accepts. Its `Debug` form hides the grant.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Welcome {
    /// [`CORE_VERSION`] of the program.
    pub core: u32,
    /// The program's name.
    pub program: String,
    /// The families that it serves on the connection, of those that the tool asked for.
    pub served: Vec<Family>,
    /// Those that it does not, and why.
    pub refused: Vec<Refusal>,
    /// How many requests the connection may have in flight.
    pub in_flight: InFlight,
    /// The events that the families served declare, each `family/name`, which the tool may
    /// subscribe to ([`SUBSCRIBE`]); none in a welcome that does not list them, as a program's
    /// before them.
    #[serde(default)]
    pub events: Vec<String>,
    /// The grant that the person gave the agent by *Always allow this agent*: 128 bits as text,
    /// which the tool keeps and gives as its hello's secret to be welcomed again without a prompt.
    /// None otherwise, and in the welcome of a program before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<String>,
    /// The level at which the session starts, as [`Level`]'s `Display` writes it, which the person
    /// may change later without a word to the tool; none in the welcome of a program before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
}

impl Welcome {
    /// The level at which the session starts ([`Welcome::level`]); none where the program gives
    /// none, or one that this version does not know.
    pub fn starts_at(&self) -> Option<Level> {
        self.level.as_deref().and_then(Level::from_word)
    }
}

impl fmt::Debug for Welcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Welcome")
            .field("core", &self.core)
            .field("program", &self.program)
            .field("served", &self.served)
            .field("refused", &self.refused)
            .field("in_flight", &self.in_flight)
            .field("events", &self.events)
            .field("grant", &self.grant.as_ref().map(|_| "hidden"))
            .field("level", &self.level)
            .finish()
    }
}

/// A family that the tool asked for and the program does not serve.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Refusal {
    /// The family, as the tool asked for it.
    pub family: Family,
    /// Why: the program serves another version, or none.
    pub reason: String,
    /// The version of it that the program serves; none when it serves none, or in the welcome of
    /// a program of before this field, which a tool reads as none. A tool compares it with its
    /// own to tell which side is older
    /// (`docs/adr/0275-a-familys-refusal-gives-the-version-that-the-program-serves.md`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub served: Option<u32>,
}

/// The family that a method names: what comes before its `/`.
fn family_of(method: &str) -> Option<(&str, &str)> {
    method
        .split_once('/')
        .filter(|(family, name)| !family.is_empty() && !name.is_empty())
}

/// The program's end of a session: it reads the hello, refuses it or welcomes it with the families
/// it serves, hands each request of a family served to the program, and writes the answers.
///
/// A connection's requests are in flight from the moment the session hands them to the program
/// until the carrier takes their answers to write them ([`ProgramSession::written`]): the program
/// may answer them in
/// any order, each once, by its number. The session refuses a request past its
/// [`InFlight`], and one whose number is in flight already.
///
/// It holds no connection: its carrier gives it each message that a [`Reader`](crate::Reader)
/// read, and sends the bytes that it gives back.
#[derive(Debug)]
pub struct ProgramSession {
    program: String,
    families: Vec<Family>,
    /// The events that the families declare, `family/name`.
    events: BTreeSet<String>,
    in_flight: InFlight,
    /// The families served on this connection, once its hello is welcomed.
    served: Option<BTreeSet<String>>,
    /// What the tool reads, as its hello said.
    reads: Limits,
    /// The requests in flight, by number: the size of each one's line.
    flying: BTreeMap<u64, usize>,
    /// The hello that waits for the person's answer, once the door asked.
    asking: Option<Asking>,
}

/// A hello that waits for the person's answer: the welcome that the program would give it.
#[derive(Debug)]
struct Asking {
    /// The hello's number, which the answer gives back.
    id: u64,
    agent: Named,
    client: Named,
    reads: Limits,
    welcome: Welcome,
}

/// What the program's end makes of a message from the tool.
#[derive(Debug)]
#[non_exhaustive]
pub enum FromTool {
    /// The hello, welcomed: who connected, and the answer to send.
    Welcomed {
        /// The agent, as it names itself.
        agent: Named,
        /// The program that carries it.
        client: Named,
        /// How large an answer's line, and the bytes after it, the tool reads: what bounds a page
        /// of a list ([`Page::new`](crate::page::Page::new)).
        reads: Limits,
        /// The level at which the session starts, which the welcome says too.
        level: Level,
        /// The welcome, to send.
        reply: Vec<u8>,
    },
    /// The hello of an agent that the program asks the person about ([`Door::admit`]): the
    /// carrier shows the person the agent, its client and the executable that the system names,
    /// and gives the answer to [`ProgramSession::allow`] or [`ProgramSession::refuse_asked`]. It
    /// sends nothing meanwhile, and the tool waits.
    Ask {
        /// The agent, as it names itself.
        agent: Named,
        /// The program that carries it, as it names itself.
        client: Named,
        /// How large an answer's line, and the bytes after it, the tool reads, as
        /// [`FromTool::Welcomed`]'s, once the person allows it.
        reads: Limits,
    },
    /// The first message refused, as not a hello, of another core, without the carrier's secret
    /// where the door asks no one, of an agent refused in this run, or by the person: the answer
    /// to send, after which the connection is closed.
    Refused {
        /// Why, which the answer says too. It may quote what the tool sent: a log escapes it.
        reason: String,
        /// The refusal, to send.
        reply: Vec<u8>,
    },
    /// A request of a family served, for the program to answer ([`ProgramSession::answer`]),
    /// now in flight.
    Request {
        /// Its number, which the answer gives back.
        id: u64,
        /// Its family, `play`.
        family: String,
        /// What it asks of the family, `pause`.
        name: String,
        /// Its parameters, `Value::Null` for none.
        params: Value,
        /// The bytes that followed it.
        bytes: Vec<u8>,
    },
    /// A message that the session answers itself: a request of a family not served, past the
    /// requests in flight, of a number in flight already, or a second hello. The answer, to send.
    Answered {
        /// The answer, to send.
        reply: Vec<u8>,
    },
    /// A subscription to `events` ([`SUBSCRIBE`]), each declared by a family served, now in
    /// flight: its carrier answers it `{}` ([`ProgramSession::subscribed`]) and starts the
    /// subscription as it takes that answer to write it, so that the first value follows the
    /// answer; one cancelled before is answered [`Fault::CANCELLED`], and starts nothing.
    Subscribe {
        /// Its number, which the answer gives back.
        id: u64,
        /// The events, each named once, in their order.
        events: Vec<String>,
    },
    /// The end of the subscriptions to `events` ([`UNSUBSCRIBE`]), now in flight: its carrier
    /// ends them as it takes the answer to write it, so that none comes after the answer.
    Unsubscribe {
        /// Its number, which the answer gives back.
        id: u64,
        /// The events, each named once, in their order.
        events: Vec<String>,
    },
    /// The tool gives up the request in flight numbered `id` ([`CANCEL`]): the program answers it
    /// still, with [`Fault::CANCELLED`] if it changed nothing yet.
    Cancel {
        /// The request's number.
        id: u64,
    },
    /// A message that asks nothing of the program: a cancel of no request in flight, another
    /// event, or an answer, which a tool does not send it.
    Ignored,
}

impl ProgramSession {
    /// The end of `program`, which serves `families`, each at one version, whose `events`, each
    /// `family/name`, a tool may subscribe to, and which takes `in_flight` requests at once.
    ///
    /// # Panics
    ///
    /// If an event is not `family/name` of one of `families`: a program's own mistake.
    pub fn new(
        program: impl Into<String>,
        families: Vec<Family>,
        events: Vec<String>,
        in_flight: InFlight,
    ) -> Self {
        for event in &events {
            assert!(
                family_of(event)
                    .is_some_and(|(family, _)| families.iter().any(|served| served.name == family)),
                "the event {event:?} is not `family/name` of a family that the program serves"
            );
        }
        Self {
            program: program.into(),
            families,
            events: events.into_iter().collect(),
            in_flight,
            served: None,
            reads: Limits::HELLO,
            flying: BTreeMap::new(),
            asking: None,
        }
    }

    /// Whether the hello was welcomed.
    pub fn welcomed(&self) -> bool {
        self.served.is_some()
    }

    /// What the program makes of `frame`, the next message from the tool. A hello is judged by
    /// `door`, `proof` saying what its secret proves, the carrier's token, a grant of the
    /// person's or neither, compared as the carrier must: in a time that does not depend on where
    /// it differs. While the person is asked, a request is answered [`Fault::INVALID`] and anything
    /// else ignored: a tool waits for its welcome.
    ///
    /// # Errors
    ///
    /// [`AgentError::Unwritable`] when an answer cannot be written, which no answer of the core's
    /// own is.
    pub fn receive(
        &mut self,
        frame: Frame,
        door: &Door,
        proof: impl FnOnce(&Hello) -> Proof,
    ) -> Result<FromTool, AgentError> {
        if self.asking.is_some() {
            return match frame.message {
                Message::Request { id, .. } => encode(
                    &Message::Response {
                        id: Some(id),
                        outcome: Err(Fault::new(
                            Fault::INVALID,
                            "the hello waits for the person's answer: a tool waits for its welcome",
                        )),
                    },
                    0,
                )
                .map(|reply| FromTool::Answered { reply }),
                _ => Ok(FromTool::Ignored),
            };
        }
        let Some(served) = &self.served else {
            return self.hello(frame.message, door, proof);
        };
        let (id, method, params) = match frame.message {
            Message::Request { id, method, params } => (id, method, params),
            Message::Event { method, params } if method == CANCEL => {
                // A cancel that does not read, or names no request in flight, is ignored: it may
                // have crossed its request's answer.
                // An object alone, as before its type: `serde` would read `[12]` as `{"id": 12}`.
                return Ok(Some(params)
                    .filter(Value::is_object)
                    .and_then(|params| serde_json::from_value::<Cancel>(params).ok())
                    .map(|cancel| cancel.id)
                    .filter(|id| self.flying.contains_key(id))
                    .map_or(FromTool::Ignored, |id| FromTool::Cancel { id }));
            }
            _ => return Ok(FromTool::Ignored),
        };
        let fault = |code, message: String| {
            encode(
                &Message::Response {
                    id: Some(id),
                    outcome: Err(Fault::new(code, message)),
                },
                0,
            )
            .map(|reply| FromTool::Answered { reply })
        };
        if method == HELLO {
            return fault(
                Fault::INVALID,
                "a hello again: the connection is open".to_owned(),
            );
        }
        // The core's own requests name no family, and are read below.
        let subscription = method == SUBSCRIBE || method == UNSUBSCRIBE;
        let (family, name) = match family_of(&method) {
            _ if subscription => ("", ""),
            Some(named) => named,
            None => {
                return fault(
                    Fault::NO_METHOD,
                    format!("{method:?} names no family: a method is `family/name`"),
                );
            }
        };
        if !subscription && !served.contains(family) {
            return fault(
                Fault::NOT_SERVED,
                format!("the program does not serve the family {family:?} on this connection"),
            );
        }
        if self.flying.contains_key(&id) {
            return fault(
                Fault::INVALID,
                format!("the request {id} is in flight already: each in flight has its own number"),
            );
        }
        let bytes = self.flying.values().sum::<usize>();
        if self.flying.len() >= self.in_flight.requests
            || bytes.saturating_add(frame.line) > self.in_flight.bytes
        {
            return fault(
                Fault::BUSY,
                format!(
                    "{} requests in flight, of {} bytes, and the program takes {} of {}: ask again \
                     once an answer came",
                    self.flying.len(),
                    bytes,
                    self.in_flight.requests,
                    self.in_flight.bytes
                ),
            );
        }
        if subscription {
            let events = match self.events_named(served, &params) {
                Ok(events) => events,
                Err((code, why)) => return fault(code, why),
            };
            self.flying.insert(id, frame.line);
            return Ok(if method == SUBSCRIBE {
                FromTool::Subscribe { id, events }
            } else {
                FromTool::Unsubscribe { id, events }
            });
        }
        self.flying.insert(id, frame.line);
        Ok(FromTool::Request {
            id,
            family: family.to_owned(),
            name: name.to_owned(),
            params,
            bytes: frame.bytes,
        })
    }

    /// The answer to the request numbered `id`, its outcome, followed by `bytes` bytes: its line,
    /// and how many bytes the carrier sends after it at once, either `bytes` or none. An answer
    /// larger than the tool reads ([`Hello::limits`]) is replaced by [`Fault::TOO_LARGE`], with
    /// no bytes after it. The request stays in flight until the carrier says that it takes the
    /// answer to write it ([`ProgramSession::written`]).
    ///
    /// # Errors
    ///
    /// [`AgentError::Unwritable`] when the result cannot be written as JSON.
    pub fn answer(
        &self,
        id: u64,
        outcome: Result<Value, Fault>,
        bytes: usize,
    ) -> Result<(Vec<u8>, usize), AgentError> {
        let line = encode(
            &Message::Response {
                id: Some(id),
                outcome,
            },
            bytes,
        )?;
        // The line's end is not counted, as a reader counts it.
        let size = line.len() - 1;
        if size <= self.reads.line && bytes as u64 <= self.reads.bytes {
            return Ok((line, bytes));
        }
        let too_large = Fault::new(
            Fault::TOO_LARGE,
            format!(
                "the answer's line holds {size} bytes and {bytes} follow it, past the {} and {} \
                 that the tool reads",
                self.reads.line, self.reads.bytes
            ),
        );
        let line = encode(
            &Message::Response {
                id: Some(id),
                outcome: Err(too_large),
            },
            0,
        )?;
        Ok((line, 0))
    }

    /// The answer to the subscription, or its end, numbered `id`: `{}`, as
    /// [`ProgramSession::answer`] writes it.
    ///
    /// # Errors
    ///
    /// As [`ProgramSession::answer`], which this answer never is.
    pub fn subscribed(&self, id: u64) -> Result<Vec<u8>, AgentError> {
        self.answer(id, Ok(Value::Object(serde_json::Map::new())), 0)
            .map(|(line, _)| line)
    }

    /// The event `method`, `family/name`, holding `params`, to send: `None` when its line is larger
    /// than the tool reads ([`Hello::limits`]), which would lose the connection's framing, so that
    /// its carrier drops it, and says so.
    ///
    /// # Errors
    ///
    /// [`AgentError::Unwritable`] when `params` cannot be written as JSON.
    pub fn event(&self, method: &str, params: Value) -> Result<Option<Vec<u8>>, AgentError> {
        let line = encode(
            &Message::Event {
                method: method.to_owned(),
                params,
            },
            0,
        )?;
        Ok((line.len() - 1 <= self.reads.line).then_some(line))
    }

    /// The events that a subscription's `params` name, `{"events": [...]}`, each once, in their
    /// order; or the fault's code and why, for parameters that do not read so, a name of a family
    /// not `served`, or one that its family does not declare.
    fn events_named(
        &self,
        served: &BTreeSet<String>,
        params: &Value,
    ) -> Result<Vec<String>, (i64, String)> {
        let bad = |why: String| (Fault::BAD_PARAMS, why);
        let names = params
            .get("events")
            .and_then(Value::as_array)
            .filter(|names| !names.is_empty())
            .ok_or_else(|| {
                bad("the parameters name no events: `{\"events\": [\"family/name\"]}`".to_owned())
            })?;
        let mut events: Vec<String> = Vec::new();
        for name in names {
            let name = name
                .as_str()
                .ok_or_else(|| bad(format!("{name} names no event: an event is `family/name`")))?;
            let family = family_of(name)
                .ok_or_else(|| {
                    bad(format!(
                        "{name:?} names no event: an event is `family/name`"
                    ))
                })?
                .0;
            if !served.contains(family) {
                return Err((
                    Fault::NOT_SERVED,
                    format!("the program does not serve the family {family:?} on this connection"),
                ));
            }
            if !self.events.contains(name) {
                return Err(bad(format!(
                    "the family {family:?} declares no event {name:?}"
                )));
            }
            if !events.iter().any(|event| event == name) {
                events.push(name.to_owned());
            }
        }
        Ok(events)
    }

    /// The carrier takes the answer to the request numbered `id` to write it: the request is no
    /// longer in flight, and its place is free. A carrier says so before any byte of the answer
    /// can reach the tool, which frees its own place once it reads the answer and may send again
    /// at once: said after, that request would find the place still held, and be answered
    /// [`Fault::BUSY`]. A number not in flight is ignored.
    pub fn written(&mut self, id: u64) {
        self.flying.remove(&id);
    }

    /// The refusal of a connection's first message, the request numbered `id`, or none when it was
    /// not a request, for `reason` that the carrier gives, as when it welcomes as many connections
    /// as it takes: the answer to send, after which the connection is closed.
    ///
    /// # Errors
    ///
    /// As [`ProgramSession::answer`], which no refusal is.
    pub fn refuse(&self, id: Option<u64>, reason: &str) -> Result<Vec<u8>, AgentError> {
        encode(
            &Message::Response {
                id,
                outcome: Err(Fault::new(Fault::NOT_WELCOME, reason)),
            },
            0,
        )
    }

    /// The answer to a line that could not be read as a message, sent before the connection is
    /// closed: no request is known to answer, and its number is none.
    ///
    /// # Errors
    ///
    /// As [`ProgramSession::answer`].
    pub fn unreadable(&self, why: &str) -> Result<Vec<u8>, AgentError> {
        encode(
            &Message::Response {
                id: None,
                outcome: Err(Fault::new(Fault::PARSE, why)),
            },
            0,
        )
    }

    fn hello(
        &mut self,
        message: Message,
        door: &Door,
        proof: impl FnOnce(&Hello) -> Proof,
    ) -> Result<FromTool, AgentError> {
        // A hello's version of the core, read before the rest: another core's hello may not read
        // as this one's, and its refusal says why.
        let mut core = None;
        let (id, hello) = match message {
            Message::Request { id, method, params } if method == HELLO => {
                core = params.get("core").and_then(Value::as_u64);
                (Some(id), serde_json::from_value::<Hello>(params))
            }
            // Answered by its number, so that the tool reads the refusal as its own.
            Message::Request { id, .. } => (Some(id), Err(serde::de::Error::custom("not a hello"))),
            _ => (None, Err(serde::de::Error::custom("not a hello"))),
        };
        let refuse = |reason: String| {
            encode(
                &Message::Response {
                    id,
                    outcome: Err(Fault::new(Fault::NOT_WELCOME, reason.clone())),
                },
                0,
            )
            .map(|reply| FromTool::Refused { reason, reply })
        };
        if let Some(core) = core.filter(|&core| core != u64::from(CORE_VERSION)) {
            return refuse(format!(
                "the tool speaks version {core} of the core, the program version {CORE_VERSION}"
            ));
        }
        let hello = match hello {
            Ok(hello) => hello,
            Err(error) => return refuse(format!("the first message is not a hello: {error}")),
        };
        let admission = door.admit(&hello, proof(&hello));
        if let Admission::Refuse(reason) = admission {
            return refuse(reason);
        }
        let mut served = Vec::new();
        let mut refused = Vec::new();
        for asked in hello.families {
            match self
                .families
                .iter()
                .find(|family| family.name == asked.name)
            {
                Some(family) if family.version == asked.version => served.push(asked),
                Some(family) => refused.push(Refusal {
                    reason: format!(
                        "the program serves version {} of {:?}",
                        family.version, family.name
                    ),
                    family: asked,
                    served: Some(family.version),
                }),
                None => refused.push(Refusal {
                    reason: format!("the program does not serve {:?}", asked.name),
                    family: asked,
                    served: None,
                }),
            }
        }
        let events = self
            .events
            .iter()
            .filter(|event| {
                family_of(event)
                    .is_some_and(|(family, _)| served.iter().any(|served| served.name == family))
            })
            .cloned()
            .collect();
        let welcome = Welcome {
            core: CORE_VERSION,
            program: self.program.clone(),
            served,
            refused,
            in_flight: self.in_flight,
            events,
            grant: None,
            level: None,
        };
        let asking = Asking {
            id: id.expect("a hello read is a request"),
            agent: hello.agent,
            client: hello.client,
            reads: hello.limits,
            welcome,
        };
        let Admission::Welcome(level) = admission else {
            let ask = FromTool::Ask {
                agent: asking.agent.clone(),
                client: asking.client.clone(),
                reads: asking.reads,
            };
            self.asking = Some(asking);
            return Ok(ask);
        };
        self.welcome(asking, level)
    }

    /// The person allowed the agent whose hello waits ([`FromTool::Ask`]) at `level`: this time, or
    /// always, `grant` then the credential of 128 bits that its carrier drew, which the welcome
    /// gives the tool and the carrier keeps hashed. The hello is welcomed.
    ///
    /// # Errors
    ///
    /// [`AgentError::OutOfTurn`] when no hello waits for the person's answer;
    /// [`AgentError::Unwritable`] as [`ProgramSession::receive`].
    pub fn allow(&mut self, level: Level, grant: Option<String>) -> Result<FromTool, AgentError> {
        let mut asking = self.asking.take().ok_or(AgentError::OutOfTurn(
            "no hello waits for the person's answer",
        ))?;
        asking.welcome.grant = grant;
        self.welcome(asking, level)
    }

    /// The person refused the agent whose hello waits ([`FromTool::Ask`]), or the program gave up
    /// asking: `door` refuses that agent and its client for the rest of the run without asking
    /// again, and the hello is refused.
    ///
    /// # Errors
    ///
    /// As [`ProgramSession::allow`].
    pub fn refuse_asked(&mut self, door: &mut Door) -> Result<FromTool, AgentError> {
        let asking = self.asking.take().ok_or(AgentError::OutOfTurn(
            "no hello waits for the person's answer",
        ))?;
        door.refuse(&asking.agent, &asking.client);
        let reason = "the person refused this agent".to_owned();
        let reply = encode(
            &Message::Response {
                id: Some(asking.id),
                outcome: Err(Fault::new(Fault::NOT_WELCOME, reason.clone())),
            },
            0,
        )?;
        Ok(FromTool::Refused { reason, reply })
    }

    /// Whether a hello waits for the person's answer.
    pub fn asking(&self) -> bool {
        self.asking.is_some()
    }

    /// Welcomes the hello that `asking` holds at `level`.
    fn welcome(&mut self, asking: Asking, level: Level) -> Result<FromTool, AgentError> {
        let Asking {
            id,
            agent,
            client,
            reads,
            mut welcome,
        } = asking;
        welcome.level = Some(level.to_string());
        let reply = encode(
            &Message::Response {
                id: Some(id),
                outcome: Ok(serde_json::to_value(&welcome).map_err(AgentError::unwritable)?),
            },
            0,
        )?;
        self.served = Some(
            welcome
                .served
                .into_iter()
                .map(|family| family.name)
                .collect(),
        );
        self.reads = reads;
        Ok(FromTool::Welcomed {
            agent,
            client,
            reads,
            level,
            reply,
        })
    }
}

/// The tool's end of a session: it writes the hello and each request, numbered, and reads the
/// program's answers and events.
///
/// Several requests may be in flight, within the [`InFlight`] that the program's welcome states:
/// the session refuses one past it ([`AgentError::Full`]), and the carrier waits for an answer to
/// send it. Answers come in any order, each matched to its request by its number.
///
/// It holds no connection: its carrier sends the bytes that it gives, and gives it each message
/// that a [`Reader`](crate::Reader) read.
#[derive(Debug, Default)]
pub struct ToolSession {
    next: u64,
    /// The requests sent and not answered yet, by number: the size of each one's line.
    waiting: BTreeMap<u64, usize>,
    /// The families served, once the program welcomed the hello.
    served: Option<BTreeSet<String>>,
    /// How many requests the program takes in flight, as its welcome said.
    in_flight: Option<InFlight>,
    /// The events that the program declares, as its welcome listed them.
    events: BTreeSet<String>,
    /// Whether the hello was sent.
    greeted: bool,
}

/// What the tool's end makes of a message from the program.
#[derive(Debug, PartialEq)]
#[non_exhaustive]
pub enum FromProgram {
    /// The hello welcomed.
    Welcomed(Welcome),
    /// The hello refused, and why; the program closes the connection.
    Refused(String),
    /// The answer to a request.
    Response {
        /// The request's number.
        id: u64,
        /// Its result, or why it failed.
        outcome: Result<Value, Fault>,
        /// The bytes that followed it.
        bytes: Vec<u8>,
    },
    /// An event.
    Event {
        /// What it tells, `family/name`.
        method: String,
        /// What it holds.
        params: Value,
        /// The bytes that followed it.
        bytes: Vec<u8>,
    },
    /// The program could not read a line that the tool sent, and closes the connection.
    Unreadable(Fault),
}

impl ToolSession {
    /// A session that has said nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The hello, the first message, to send.
    ///
    /// # Errors
    ///
    /// [`AgentError::OutOfTurn`] for a second hello; [`AgentError::Unwritable`] when it cannot be
    /// written.
    pub fn hello(&mut self, hello: &Hello) -> Result<Vec<u8>, AgentError> {
        if self.greeted {
            return Err(AgentError::OutOfTurn("the hello was sent already"));
        }
        let params = serde_json::to_value(hello).map_err(AgentError::unwritable)?;
        let (id, bytes) = self.numbered(HELLO, params)?;
        self.next += 1;
        self.waiting.insert(id, bytes.len() - 1);
        self.greeted = true;
        Ok(bytes)
    }

    /// The request `method`, `family/name`, with `params`, to send: its number, and its bytes.
    /// It is in flight until its answer is read.
    ///
    /// # Errors
    ///
    /// [`AgentError::OutOfTurn`] before the welcome; [`AgentError::NotServed`] for a family that
    /// the program does not serve on the connection; [`AgentError::Full`] when it would pass the
    /// requests in flight that the program takes, until an answer comes; [`AgentError::TooLarge`]
    /// for a request larger alone than their bytes; [`AgentError::Unwritable`] when the
    /// parameters cannot be written. None of them uses a number.
    pub fn request(&mut self, method: &str, params: Value) -> Result<(u64, Vec<u8>), AgentError> {
        let Some(served) = &self.served else {
            return Err(AgentError::OutOfTurn(
                "a request before the program's welcome",
            ));
        };
        let family = family_of(method).map_or(method, |(family, _)| family);
        if !served.contains(family) {
            return Err(AgentError::NotServed(family.to_owned()));
        }
        self.in_flight(method, params)
    }

    /// The subscription to `events` ([`SUBSCRIBE`]), each `family/name`, to send: its number,
    /// and its bytes. It is in flight until its answer is read, after which each event comes, its
    /// current value first.
    ///
    /// # Errors
    ///
    /// As [`ToolSession::request`]; [`AgentError::NotDeclared`] for an event that the welcome does
    /// not list, and for none.
    pub fn subscribe(&mut self, events: &[&str]) -> Result<(u64, Vec<u8>), AgentError> {
        self.subscription(SUBSCRIBE, events)
    }

    /// The end of the subscriptions to `events` ([`UNSUBSCRIBE`]), to send: its number, and its
    /// bytes. None of them comes after its answer.
    ///
    /// # Errors
    ///
    /// As [`ToolSession::subscribe`].
    pub fn unsubscribe(&mut self, events: &[&str]) -> Result<(u64, Vec<u8>), AgentError> {
        self.subscription(UNSUBSCRIBE, events)
    }

    fn subscription(
        &mut self,
        method: &str,
        events: &[&str],
    ) -> Result<(u64, Vec<u8>), AgentError> {
        if self.served.is_none() {
            return Err(AgentError::OutOfTurn(
                "a subscription before the program's welcome",
            ));
        }
        if let Some(event) = events.iter().find(|event| !self.events.contains(**event)) {
            return Err(AgentError::NotDeclared((*event).to_owned()));
        }
        if events.is_empty() {
            return Err(AgentError::NotDeclared(String::new()));
        }
        let params =
            serde_json::to_value(Subscription { events }).map_err(AgentError::unwritable)?;
        self.in_flight(method, params)
    }

    /// The request `method` with `params`, numbered and counted in flight, within the bounds that
    /// the welcome stated.
    fn in_flight(&mut self, method: &str, params: Value) -> Result<(u64, Vec<u8>), AgentError> {
        let Some(in_flight) = self.in_flight else {
            return Err(AgentError::OutOfTurn(
                "a request before the program's welcome",
            ));
        };
        let (id, bytes) = self.numbered(method, params)?;
        // The line's end is not counted, as the program's reader counts it.
        let size = bytes.len() - 1;
        if size > in_flight.bytes {
            return Err(AgentError::TooLarge {
                what: "a request's line",
                size: size as u64,
                limit: in_flight.bytes as u64,
            });
        }
        if self.waiting.len() >= in_flight.requests
            || self.waiting.values().sum::<usize>() + size > in_flight.bytes
        {
            return Err(AgentError::Full);
        }
        self.next += 1;
        self.waiting.insert(id, size);
        Ok((id, bytes))
    }

    /// The next number and the line of the request `method` with `params`, the number not yet
    /// used.
    fn numbered(&self, method: &str, params: Value) -> Result<(u64, Vec<u8>), AgentError> {
        let id = self.next;
        if id > MAX_EXACT_INTEGER {
            return Err(AgentError::OutOfTurn("every number of a request was used"));
        }
        let bytes = encode(
            &Message::Request {
                id,
                method: method.to_owned(),
                params,
            },
            0,
        )?;
        Ok((id, bytes))
    }

    /// The cancel of the request numbered `id` ([`CANCEL`]), to send, or `None` when no such
    /// request waits for its answer. The request stays in flight until its answer comes, which it
    /// still does.
    ///
    /// # Errors
    ///
    /// [`AgentError::Unwritable`], which no cancel is.
    pub fn cancel(&self, id: u64) -> Result<Option<Vec<u8>>, AgentError> {
        if !self.waiting.contains_key(&id) {
            return Ok(None);
        }
        encode(
            &Message::Event {
                method: CANCEL.to_owned(),
                params: serde_json::to_value(Cancel { id }).map_err(AgentError::unwritable)?,
            },
            0,
        )
        .map(Some)
    }

    /// What the tool makes of `frame`, the next message from the program.
    ///
    /// # Errors
    ///
    /// [`AgentError::Malformed`] for an answer to no request waiting, for a request from the
    /// program, which the core does not have yet, and for a welcome that does not read as one.
    pub fn receive(&mut self, frame: Frame) -> Result<FromProgram, AgentError> {
        match frame.message {
            Message::Response { id: None, outcome } => Ok(FromProgram::Unreadable(
                outcome
                    .err()
                    .unwrap_or_else(|| Fault::new(Fault::PARSE, "unreadable")),
            )),
            Message::Response {
                id: Some(id),
                outcome,
            } => {
                if self.waiting.remove(&id).is_none() {
                    return Err(AgentError::Malformed(format!(
                        "an answer to the request {id}, which waits for none"
                    )));
                }
                if self.served.is_some() {
                    return Ok(FromProgram::Response {
                        id,
                        outcome,
                        bytes: frame.bytes,
                    });
                }
                match outcome {
                    Ok(welcome) => {
                        let welcome: Welcome =
                            serde_json::from_value(welcome).map_err(|error| {
                                AgentError::Malformed(format!(
                                    "a welcome that does not read: {error}"
                                ))
                            })?;
                        self.served = Some(
                            welcome
                                .served
                                .iter()
                                .map(|family| family.name.clone())
                                .collect(),
                        );
                        self.in_flight = Some(welcome.in_flight);
                        self.events = welcome.events.iter().cloned().collect();
                        Ok(FromProgram::Welcomed(welcome))
                    }
                    Err(fault) => Ok(FromProgram::Refused(fault.message)),
                }
            }
            Message::Event { method, params } => Ok(FromProgram::Event {
                method,
                params,
                bytes: frame.bytes,
            }),
            Message::Request { method, .. } => Err(AgentError::Malformed(format!(
                "a request from the program, {method:?}, which the core does not take"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::message::{Limits, Reader};

    /// Reads the one message that `bytes` hold.
    fn frame(bytes: &[u8]) -> Frame {
        let mut reader = Reader::new(Limits {
            line: 1 << 20,
            bytes: 1 << 20,
        });
        reader.push(bytes);
        let frame = reader.message().expect("a message").expect("whole");
        assert!(reader.message().expect("nothing more").is_none());
        frame
    }

    fn hello(families: &[(&str, u32)]) -> Hello {
        Hello {
            core: CORE_VERSION,
            agent: Named::new("an agent", "1.0"),
            client: Named::new("a server", ""),
            secret: "open sesame".to_owned(),
            families: families
                .iter()
                .map(|&(name, version)| Family::new(name, version))
                .collect(),
            limits: Limits {
                line: 1 << 20,
                bytes: 1 << 20,
            },
        }
    }

    fn program() -> ProgramSession {
        ProgramSession::new(
            "a game",
            vec![Family::new("play", 1), Family::new("world", 2)],
            vec!["play/time".to_owned(), "world/changed".to_owned()],
            InFlight::DEFAULT,
        )
    }

    /// What a carrier whose token is `open sesame`, and that knows the grant `a grant`, makes of
    /// a hello's secret.
    fn the_secret(hello: &Hello) -> Proof {
        match hello.secret.as_str() {
            "open sesame" => Proof::Token(Level::Everything),
            "a pass" => Proof::Person,
            "a grant" => Proof::Grant(Level::Act),
            _ => Proof::Neither,
        }
    }

    /// Opens a session between both ends, the tool asking for `families`: the welcome.
    fn open(
        tool: &mut ToolSession,
        program: &mut ProgramSession,
        families: &[(&str, u32)],
    ) -> Welcome {
        let sent = tool.hello(&hello(families)).expect("written");
        let FromTool::Welcomed {
            agent,
            client,
            reads,
            reply,
            ..
        } = program
            .receive(frame(&sent), &Door::closed(), the_secret)
            .expect("read")
        else {
            panic!("welcomed");
        };
        assert_eq!(
            (agent.to_string(), client.to_string()),
            ("an agent 1.0".to_owned(), "a server".to_owned())
        );
        assert_eq!(
            reads,
            hello(families).limits,
            "the tool's limits given to the carrier"
        );
        match tool.receive(frame(&reply)).expect("read") {
            FromProgram::Welcomed(welcome) => welcome,
            other => panic!("welcomed, not {other:?}"),
        }
    }

    #[test]
    fn a_family_of_another_version_is_refused_alone_and_the_rest_served() {
        let (mut tool, mut program) = (ToolSession::new(), program());
        let welcome = open(
            &mut tool,
            &mut program,
            &[("play", 1), ("world", 1), ("music", 3)],
        );
        assert_eq!(welcome.program, "a game");
        assert_eq!(welcome.served, [Family::new("play", 1)]);
        assert_eq!(
            welcome.refused,
            [
                Refusal {
                    family: Family::new("world", 1),
                    reason: "the program serves version 2 of \"world\"".to_owned(),
                    served: Some(2),
                },
                Refusal {
                    family: Family::new("music", 3),
                    reason: "the program does not serve \"music\"".to_owned(),
                    served: None,
                },
            ]
        );
        let (id, sent) = tool.request("play/pause", Value::Null).expect("served");
        let FromTool::Request {
            id: asked,
            family,
            name,
            params,
            ..
        } = program
            .receive(frame(&sent), &Door::closed(), the_secret)
            .expect("read")
        else {
            panic!("a request for the program");
        };
        assert_eq!(
            (asked, family.as_str(), name.as_str(), params),
            (id, "play", "pause", Value::Null)
        );
        let (answer, follow) = program
            .answer(id, Ok(json!({ "reply": "done" })), 3)
            .expect("written");
        assert_eq!(follow, 3, "the bytes follow the answer");
        let mut answered = answer.clone();
        answered.extend([1, 2, 3]);
        assert_eq!(
            tool.receive(frame(&answered)).expect("read"),
            FromProgram::Response {
                id,
                outcome: Ok(json!({ "reply": "done" })),
                bytes: vec![1, 2, 3]
            }
        );
        assert!(matches!(
            tool.request("world/entities", Value::Null),
            Err(AgentError::NotServed(family)) if family == "world"
        ));
    }

    #[test]
    fn the_program_refuses_a_family_that_it_does_not_serve_on_the_connection() {
        let (mut tool, mut program) = (ToolSession::new(), program());
        open(&mut tool, &mut program, &[("play", 1)]);
        for (method, code) in [
            ("world/entities", Fault::NOT_SERVED),
            ("pause", Fault::NO_METHOD),
            ("play/", Fault::NO_METHOD),
            (HELLO, Fault::INVALID),
        ] {
            let sent = encode(
                &Message::Request {
                    id: 41,
                    method: method.to_owned(),
                    params: Value::Null,
                },
                0,
            )
            .expect("written");
            let FromTool::Answered { reply } = program
                .receive(frame(&sent), &Door::closed(), the_secret)
                .expect("read")
            else {
                panic!("{method}: answered by the session");
            };
            let Message::Response { id, outcome } = frame(&reply).message else {
                panic!("an answer");
            };
            assert_eq!(id, Some(41));
            assert_eq!(outcome.map_err(|fault| fault.code), Err(code), "{method}");
        }
    }

    #[test]
    fn a_hello_of_another_core_without_the_secret_or_none_is_refused() {
        let refused = |sent: Vec<u8>, why: &str| {
            let mut program = program();
            let FromTool::Refused { reason, reply } = program
                .receive(frame(&sent), &Door::closed(), the_secret)
                .expect("read")
            else {
                panic!("refused");
            };
            assert!(reason.contains(why), "{reason}");
            assert!(!program.welcomed());
            let mut tool = ToolSession::new();
            tool.hello(&hello(&[])).expect("written");
            assert_eq!(
                tool.receive(frame(&reply)).expect("read"),
                FromProgram::Refused(reason)
            );
        };
        let mut other_core = hello(&[]);
        other_core.core = CORE_VERSION + 1;
        refused(
            ToolSession::new().hello(&other_core).expect("written"),
            "version",
        );
        // A hello of the core before this one, which has no limits, is refused for its version.
        let mut before = serde_json::to_value(hello(&[])).expect("written");
        before["core"] = json!(CORE_VERSION - 1);
        before.as_object_mut().expect("an object").remove("limits");
        let before = encode(
            &Message::Request {
                id: 0,
                method: HELLO.to_owned(),
                params: before,
            },
            0,
        )
        .expect("written");
        refused(before, "version");
        let mut no_secret = hello(&[]);
        no_secret.secret = "guess".to_owned();
        refused(
            ToolSession::new().hello(&no_secret).expect("written"),
            "secret",
        );
        let request = encode(
            &Message::Request {
                id: 0,
                method: "play/pause".to_owned(),
                params: Value::Null,
            },
            0,
        )
        .expect("written");
        refused(request, "not a hello");
        let bad = encode(
            &Message::Request {
                id: 0,
                method: HELLO.to_owned(),
                params: json!({ "core": CORE_VERSION }),
            },
            0,
        )
        .expect("written");
        refused(bad, "not a hello");
    }

    #[test]
    fn the_tool_refuses_what_answers_no_request_and_asks_nothing_out_of_its_turn() {
        let mut tool = ToolSession::new();
        assert!(matches!(
            tool.request("play/pause", Value::Null),
            Err(AgentError::OutOfTurn(_))
        ));
        let mut program = program();
        open(&mut tool, &mut program, &[("play", 1)]);
        assert!(matches!(
            tool.hello(&hello(&[])),
            Err(AgentError::OutOfTurn(_))
        ));
        let (stray, _) = program.answer(99, Ok(Value::Null), 0).expect("written");
        assert!(matches!(
            tool.receive(frame(&stray)),
            Err(AgentError::Malformed(_))
        ));
        let (id, _) = tool.request("play/state", Value::Null).expect("served");
        let (answer, _) = program.answer(id, Ok(Value::Null), 0).expect("written");
        tool.receive(frame(&answer)).expect("answered once");
        assert!(
            matches!(tool.receive(frame(&answer)), Err(AgentError::Malformed(_))),
            "a request is answered once"
        );
        let unreadable = program.unreadable("not JSON").expect("written");
        assert_eq!(
            tool.receive(frame(&unreadable)).expect("read"),
            FromProgram::Unreadable(Fault::new(Fault::PARSE, "not JSON"))
        );
    }

    /// The program's end taking `in_flight`, opened by a tool that asks for `play`.
    fn opened(in_flight: InFlight) -> (ToolSession, ProgramSession, Welcome) {
        let mut tool = ToolSession::new();
        let mut program = ProgramSession::new(
            "a game",
            vec![Family::new("play", 1)],
            vec!["play/time".to_owned()],
            in_flight,
        );
        let welcome = open(&mut tool, &mut program, &[("play", 1)]);
        (tool, program, welcome)
    }

    /// The line of the request `id` to `play/state`, written as a tool that keeps no count would.
    fn raw_request(id: u64) -> Vec<u8> {
        encode(
            &Message::Request {
                id,
                method: "play/state".to_owned(),
                params: Value::Null,
            },
            0,
        )
        .expect("written")
    }

    /// The fault's code of `answer`, a reply that the session wrote itself.
    fn fault_code(answer: FromTool) -> i64 {
        let FromTool::Answered { reply } = answer else {
            panic!("answered by the session, not {answer:?}");
        };
        match frame(&reply).message {
            Message::Response {
                outcome: Err(fault),
                ..
            } => fault.code,
            other => panic!("a fault, not {other:?}"),
        }
    }

    #[test]
    fn requests_in_flight_are_answered_in_any_order_each_once_within_the_program_s_bounds() {
        let (mut tool, mut program, welcome) = opened(InFlight {
            requests: 2,
            bytes: 1 << 20,
        });
        assert_eq!(
            welcome.in_flight.requests, 2,
            "the welcome states its bounds"
        );
        let (first, sent_first) = tool.request("play/state", Value::Null).expect("in flight");
        let (second, sent_second) = tool.request("play/pause", Value::Null).expect("in flight");
        assert!(
            matches!(
                tool.request("play/stop", Value::Null),
                Err(AgentError::Full)
            ),
            "the tool holds back a third"
        );
        for sent in [&sent_first, &sent_second] {
            assert!(matches!(
                program
                    .receive(frame(sent), &Door::closed(), the_secret)
                    .expect("read"),
                FromTool::Request { .. }
            ));
        }
        assert_eq!(program.flying.len(), 2);
        // The second answered first.
        for id in [second, first] {
            let (answer, _) = program.answer(id, Ok(json!(id)), 0).expect("written");
            program.written(id);
            assert_eq!(
                tool.receive(frame(&answer)).expect("its own answer"),
                FromProgram::Response {
                    id,
                    outcome: Ok(json!(id)),
                    bytes: Vec::new()
                }
            );
        }
        assert_eq!(program.flying.len(), 0);
        let (third, _) = tool.request("play/stop", Value::Null).expect("room again");
        assert_eq!(third, second + 1, "a request held back used no number");
    }

    #[test]
    fn the_program_answers_busy_past_its_bounds_and_frees_a_place_once_its_answer_is_written() {
        let (_, mut program, _) = opened(InFlight {
            requests: 2,
            bytes: 1 << 20,
        });
        for id in [10, 11] {
            assert!(matches!(
                program.receive(frame(&raw_request(id)), &Door::closed(), the_secret),
                Ok(FromTool::Request { .. })
            ));
        }
        let busy = program.receive(frame(&raw_request(12)), &Door::closed(), the_secret);
        assert_eq!(fault_code(busy.expect("read")), Fault::BUSY);
        // Answered, not yet written: still in flight.
        program.answer(10, Ok(Value::Null), 0).expect("written");
        let busy = program.receive(frame(&raw_request(13)), &Door::closed(), the_secret);
        assert_eq!(fault_code(busy.expect("read")), Fault::BUSY);
        program.written(10);
        assert!(matches!(
            program.receive(frame(&raw_request(14)), &Door::closed(), the_secret),
            Ok(FromTool::Request { id: 14, .. })
        ));
        // The bytes too: a line fits, and a second one passes them.
        let line = raw_request(20).len() - 1;
        let (mut tool, mut program, _) = opened(InFlight {
            requests: 16,
            bytes: line + line / 2,
        });
        // The tool holds back what would pass them too, whose line is as long, and refuses one
        // larger alone than their bytes, using no number.
        assert!(matches!(
            tool.request("play/state", json!("x".repeat(line))),
            Err(AgentError::TooLarge { .. })
        ));
        tool.request("play/state", Value::Null).expect("in flight");
        assert!(matches!(
            tool.request("play/state", Value::Null),
            Err(AgentError::Full)
        ));
        assert!(matches!(
            program.receive(frame(&raw_request(20)), &Door::closed(), the_secret),
            Ok(FromTool::Request { .. })
        ));
        let busy = program.receive(frame(&raw_request(21)), &Door::closed(), the_secret);
        assert_eq!(fault_code(busy.expect("read")), Fault::BUSY);
    }

    #[test]
    fn a_number_already_in_flight_is_refused() {
        let (_, mut program, _) = opened(InFlight::DEFAULT);
        assert!(matches!(
            program.receive(frame(&raw_request(5)), &Door::closed(), the_secret),
            Ok(FromTool::Request { .. })
        ));
        let again = program.receive(frame(&raw_request(5)), &Door::closed(), the_secret);
        assert_eq!(fault_code(again.expect("read")), Fault::INVALID);
        assert_eq!(program.flying.len(), 1, "the refused one is not in flight");
    }

    #[test]
    fn a_cancel_names_a_request_in_flight_and_is_ignored_otherwise() {
        let (mut tool, mut program, _) = opened(InFlight::DEFAULT);
        let (id, sent) = tool.request("play/state", Value::Null).expect("in flight");
        program
            .receive(frame(&sent), &Door::closed(), the_secret)
            .expect("read");
        // Parameters that are no object do not read, even an array that holds the number.
        for params in [json!([id]), json!(id), Value::Null] {
            let unreadable = encode(
                &Message::Event {
                    method: CANCEL.to_owned(),
                    params,
                },
                0,
            )
            .expect("written");
            assert!(matches!(
                program.receive(frame(&unreadable), &Door::closed(), the_secret),
                Ok(FromTool::Ignored)
            ));
        }
        let cancel = tool.cancel(id).expect("written").expect("in flight");
        assert!(matches!(
            program.receive(frame(&cancel), &Door::closed(), the_secret),
            Ok(FromTool::Cancel { id: cancelled }) if cancelled == id
        ));
        assert!(
            tool.cancel(id + 1).expect("written").is_none(),
            "no cancel of what was not asked"
        );
        // One that crossed its request's answer, or that does not read.
        let (answer, _) = program
            .answer(id, Err(Fault::new(Fault::CANCELLED, "cancelled")), 0)
            .expect("written");
        program.written(id);
        assert!(matches!(
            program.receive(frame(&cancel), &Door::closed(), the_secret),
            Ok(FromTool::Ignored)
        ));
        let unreadable = encode(
            &Message::Event {
                method: CANCEL.to_owned(),
                params: json!({ "id": "twelve" }),
            },
            0,
        )
        .expect("written");
        assert!(matches!(
            program.receive(frame(&unreadable), &Door::closed(), the_secret),
            Ok(FromTool::Ignored)
        ));
        assert!(matches!(
            tool.receive(frame(&answer)).expect("its answer"),
            FromProgram::Response {
                outcome: Err(Fault {
                    code: Fault::CANCELLED,
                    ..
                }),
                ..
            }
        ));
    }

    #[test]
    fn an_answer_past_what_the_tool_reads_becomes_a_fault_without_its_bytes() {
        let mut tool = ToolSession::new();
        let mut program = program();
        let mut asked = hello(&[("play", 1)]);
        asked.limits = Limits {
            line: 200,
            bytes: 10,
        };
        let sent = tool.hello(&asked).expect("written");
        let FromTool::Welcomed { reply, .. } = program
            .receive(frame(&sent), &Door::closed(), the_secret)
            .expect("read")
        else {
            panic!("welcomed");
        };
        tool.receive(frame(&reply)).expect("welcomed");
        let too_large = |(mut line, follow): (Vec<u8>, usize)| {
            line.resize(line.len() + follow, 0);
            match frame(&line).message {
                Message::Response {
                    outcome: Err(fault),
                    ..
                } => fault.code == Fault::TOO_LARGE && follow == 0,
                _ => false,
            }
        };
        let long = json!("x".repeat(300));
        assert!(too_large(program.answer(1, Ok(long), 0).expect("written")));
        assert!(too_large(
            program.answer(2, Ok(Value::Null), 11).expect("written")
        ));
        let within = program.answer(3, Ok(Value::Null), 10).expect("written");
        assert_eq!(within.1, 10, "its bytes follow it");
        assert!(!too_large(within), "within what it reads");
    }

    #[test]
    fn a_hello_hides_its_secret() {
        let shown = format!("{:?}", hello(&[]));
        assert!(!shown.contains("sesame"), "{shown}");
        assert!(shown.contains("hidden"), "{shown}");
    }

    #[test]
    fn the_welcome_lists_the_events_of_the_families_served_and_reads_without_them() {
        let (mut tool, mut program) = (ToolSession::new(), program());
        let welcome = open(&mut tool, &mut program, &[("play", 1), ("world", 1)]);
        assert_eq!(
            welcome.events,
            ["play/time"],
            "world is refused: its events are not listed"
        );
        let mut written = serde_json::to_value(&welcome).expect("written");
        written.as_object_mut().expect("an object").remove("events");
        let read: Welcome = serde_json::from_value(written).expect("a welcome of before reads");
        assert!(read.events.is_empty());
    }

    #[test]
    fn a_refusal_gives_the_version_served_and_reads_without_it() {
        let (mut tool, mut program) = (ToolSession::new(), program());
        let welcome = open(&mut tool, &mut program, &[("world", 1)]);
        assert_eq!(welcome.refused[0].served, Some(2));
        let mut written = serde_json::to_value(&welcome.refused[0]).expect("written");
        written.as_object_mut().expect("an object").remove("served");
        let read: Refusal = serde_json::from_value(written).expect("a refusal of before reads");
        assert_eq!(read.served, None);
    }

    #[test]
    #[should_panic(expected = "\"music/beat\" is not `family/name` of a family")]
    fn a_program_declares_events_only_of_its_families() {
        let _ = ProgramSession::new(
            "a game",
            vec![Family::new("play", 1)],
            vec!["music/beat".to_owned()],
            InFlight::DEFAULT,
        );
    }

    /// The line of the core's request `method` numbered `id`, with `params`, as a tool that checks
    /// nothing would write it.
    fn core_request(id: u64, method: &str, params: Value) -> Vec<u8> {
        encode(
            &Message::Request {
                id,
                method: method.to_owned(),
                params,
            },
            0,
        )
        .expect("written")
    }

    #[test]
    fn a_subscription_names_declared_events_of_families_served_and_is_in_flight() {
        let (mut tool, mut program) = (ToolSession::new(), program());
        open(&mut tool, &mut program, &[("play", 1)]);
        let (id, sent) = tool
            .subscribe(&["play/time", "play/time"])
            .expect("declared");
        let FromTool::Subscribe { id: asked, events } = program
            .receive(frame(&sent), &Door::closed(), the_secret)
            .expect("read")
        else {
            panic!("a subscription for the carrier");
        };
        assert_eq!((asked, events), (id, vec!["play/time".to_owned()]));
        let again = core_request(id, SUBSCRIBE, json!({ "events": ["play/time"] }));
        let FromTool::Answered { reply } = program
            .receive(frame(&again), &Door::closed(), the_secret)
            .expect("read")
        else {
            panic!("answered by the session");
        };
        let Message::Response { outcome, .. } = frame(&reply).message else {
            panic!("an answer");
        };
        assert_eq!(
            outcome.map_err(|fault| fault.code),
            Err(Fault::INVALID),
            "in flight"
        );
        let answer = program.subscribed(id).expect("written");
        program.written(id);
        assert_eq!(
            tool.receive(frame(&answer)).expect("read"),
            FromProgram::Response {
                id,
                outcome: Ok(json!({})),
                bytes: Vec::new()
            }
        );
        let (id, sent) = tool.unsubscribe(&["play/time"]).expect("declared");
        assert!(matches!(
            program.receive(frame(&sent), &Door::closed(), the_secret).expect("read"),
            FromTool::Unsubscribe { id: asked, events } if asked == id && events == ["play/time"]
        ));
    }

    #[test]
    fn a_subscription_to_what_is_not_declared_or_not_served_is_refused_whole() {
        let (mut tool, mut program) = (ToolSession::new(), program());
        open(&mut tool, &mut program, &[("play", 1)]);
        for (params, code) in [
            (
                json!({ "events": ["play/time", "play/score"] }),
                Fault::BAD_PARAMS,
            ),
            (json!({ "events": ["world/changed"] }), Fault::NOT_SERVED),
            (json!({ "events": ["time"] }), Fault::BAD_PARAMS),
            (json!({ "events": [3] }), Fault::BAD_PARAMS),
            (json!({ "events": [] }), Fault::BAD_PARAMS),
            (json!(["play/time"]), Fault::BAD_PARAMS),
        ] {
            for method in [SUBSCRIBE, UNSUBSCRIBE] {
                let sent = core_request(7, method, params.clone());
                let FromTool::Answered { reply } = program
                    .receive(frame(&sent), &Door::closed(), the_secret)
                    .expect("read")
                else {
                    panic!("{method} {params}: answered by the session");
                };
                let Message::Response { outcome, .. } = frame(&reply).message else {
                    panic!("an answer");
                };
                assert_eq!(
                    outcome.map_err(|fault| fault.code),
                    Err(code),
                    "{method} {params}"
                );
            }
        }
        // None was in flight: the number serves again.
        let sent = core_request(7, SUBSCRIBE, json!({ "events": ["play/time"] }));
        assert!(matches!(
            program
                .receive(frame(&sent), &Door::closed(), the_secret)
                .expect("read"),
            FromTool::Subscribe { id: 7, .. }
        ));
        assert!(matches!(
            tool.subscribe(&["play/score"]),
            Err(AgentError::NotDeclared(event)) if event == "play/score"
        ));
        assert!(matches!(
            tool.subscribe(&[]),
            Err(AgentError::NotDeclared(_))
        ));
        assert!(matches!(
            ToolSession::new().subscribe(&["play/time"]),
            Err(AgentError::OutOfTurn(_))
        ));
    }

    #[test]
    fn a_subscription_counts_among_the_requests_in_flight() {
        let (mut tool, mut program, _) = opened(InFlight {
            requests: 1,
            bytes: 1 << 20,
        });
        let (id, sent) = tool.subscribe(&["play/time"]).expect("declared");
        assert!(matches!(
            tool.subscribe(&["play/time"]),
            Err(AgentError::Full)
        ));
        program
            .receive(frame(&sent), &Door::closed(), the_secret)
            .expect("read");
        let busy = core_request(id + 1, UNSUBSCRIBE, json!({ "events": ["play/time"] }));
        let FromTool::Answered { reply } = program
            .receive(frame(&busy), &Door::closed(), the_secret)
            .expect("read")
        else {
            panic!("answered by the session");
        };
        let Message::Response { outcome, .. } = frame(&reply).message else {
            panic!("an answer");
        };
        assert_eq!(outcome.map_err(|fault| fault.code), Err(Fault::BUSY));
    }

    #[test]
    fn an_event_larger_than_the_tool_reads_is_not_written() {
        let mut tool = ToolSession::new();
        let mut program = program();
        let mut asked = hello(&[("play", 1)]);
        asked.limits.line = 200;
        let sent = tool.hello(&asked).expect("written");
        program
            .receive(frame(&sent), &Door::closed(), the_secret)
            .expect("welcomed");
        let event = program
            .event("play/time", json!({ "paused": true }))
            .expect("written")
            .expect("within what the tool reads");
        assert_eq!(
            frame(&event).message,
            Message::Event {
                method: "play/time".to_owned(),
                params: json!({ "paused": true })
            }
        );
        let long = program
            .event("play/time", json!("x".repeat(200)))
            .expect("written");
        assert!(long.is_none(), "past the tool's line");
    }

    /// The hello of `agent`, carried by `client`, which gives `secret`.
    fn hello_of(agent: &str, client: &str, secret: &str) -> Vec<u8> {
        let mut asked = hello(&[("play", 1)]);
        asked.agent = Named::new(agent, "1.0");
        asked.client = Named::new(client, "0.1");
        asked.secret = secret.to_owned();
        ToolSession::new().hello(&asked).expect("written")
    }

    /// What `door` makes of `agent`'s hello without a token or a grant, on a new session.
    fn judged(door: &Door, agent: &str, client: &str) -> (ProgramSession, FromTool) {
        let mut program = program();
        let outcome = program
            .receive(frame(&hello_of(agent, client, "")), door, the_secret)
            .expect("read");
        (program, outcome)
    }

    /// A hello without a token or a grant waits while the person is asked, the session answering
    /// nothing else meanwhile; allowed this time, it is welcomed without a grant, and allowed
    /// always, with the grant that the carrier drew, which the tool reads and no `Debug` shows.
    #[test]
    fn a_hello_without_a_token_waits_for_the_person_and_is_welcomed_as_allowed() {
        let door = Door::asking();
        for (level, grant) in [
            (Level::Look, None),
            (Level::Act, Some("a grant of 128 bits".to_owned())),
        ] {
            let mut tool = ToolSession::new();
            let mut asking = hello(&[("play", 1)]);
            asking.secret = String::new();
            let sent = tool.hello(&asking).expect("written");
            let mut program = program();
            let FromTool::Ask { agent, client, .. } = program
                .receive(frame(&sent), &door, the_secret)
                .expect("read")
            else {
                panic!("asked");
            };
            assert_eq!(
                (agent.to_string(), client.to_string()),
                ("an agent 1.0".to_owned(), "a server".to_owned())
            );
            assert!(program.asking() && !program.welcomed());
            // A request sent before the welcome is answered so, and does not wait in flight.
            let early = program
                .receive(frame(&raw_request(3)), &door, the_secret)
                .expect("read");
            assert_eq!(fault_code(early), Fault::INVALID);
            assert!(matches!(
                program.receive(frame(&sent), &door, the_secret),
                Ok(FromTool::Answered { .. })
            ));
            let FromTool::Welcomed {
                level: started,
                reply,
                ..
            } = program.allow(level, grant.clone()).expect("allowed")
            else {
                panic!("welcomed");
            };
            assert_eq!(started, level);
            assert!(program.welcomed() && !program.asking());
            let FromProgram::Welcomed(welcome) = tool.receive(frame(&reply)).expect("read") else {
                panic!("welcomed");
            };
            assert_eq!(welcome.served, [Family::new("play", 1)]);
            assert_eq!(welcome.grant, grant);
            assert_eq!(welcome.starts_at(), Some(level), "told as it is welcomed");
            if let Some(grant) = &grant {
                assert!(!format!("{welcome:?}").contains(grant.as_str()), "hidden");
            }
            assert!(
                matches!(program.allow(level, None), Err(AgentError::OutOfTurn(_))),
                "asked once"
            );
        }
    }

    /// A refusal refuses the agent and its client for the rest of the run, whatever versions they
    /// give, without asking again, a change of listening aside; another agent is still asked, and
    /// a known secret still welcomed.
    #[test]
    fn a_refusal_is_kept_for_the_run() {
        let mut door = Door::asking();
        let (mut asked, FromTool::Ask { .. }) = judged(&door, "an agent", "a server") else {
            panic!("asked");
        };
        let FromTool::Refused { reason, reply } = asked.refuse_asked(&mut door).expect("refused")
        else {
            panic!("refused");
        };
        assert!(reason.contains("person refused"), "{reason}");
        let Message::Response { id, outcome } = frame(&reply).message else {
            panic!("an answer");
        };
        let Message::Request { id: hello_id, .. } =
            frame(&hello_of("an agent", "a server", "")).message
        else {
            panic!("a hello");
        };
        assert_eq!(id, Some(hello_id), "the hello's refusal, by its number");
        assert_eq!(outcome.map_err(|fault| fault.code), Err(Fault::NOT_WELCOME));
        assert!(!asked.welcomed() && !asked.asking());
        assert!(door.is_refused(&Named::new("an agent", "2.0"), &Named::new("a server", "")));
        door.set_asks(false);
        door.set_asks(true);
        let (_, again) = judged(&door, "an agent", "a server");
        assert!(
            matches!(&again, FromTool::Refused { reason, .. } if reason.contains("rest of the program's run")),
            "{again:?}"
        );
        assert!(matches!(
            judged(&door, "an agent", "another server").1,
            FromTool::Ask { .. }
        ));
        assert!(matches!(
            judged(&door, "another agent", "a server").1,
            FromTool::Ask { .. }
        ));
        let mut program = program();
        assert!(matches!(
            program.receive(
                frame(&hello_of("an agent", "a server", "open sesame")),
                &door,
                the_secret
            ),
            Ok(FromTool::Welcomed { .. })
        ));
    }

    /// An agent that the person detached is let in by no secret for the rest of the run, whatever
    /// versions it gives: refused by a door that asks no one, which says why, asked about by one
    /// that asks; a grant given since lets it in again, the token still does not. The person's own
    /// tool is let in whatever names it gives.
    #[test]
    fn a_detach_holds_for_the_run_whatever_secret_comes() {
        let agent = Named::new("an agent", "7.0");
        let server = Named::new("a server", "");
        let outcome = |door: &Door, agent: &str, secret: &str| {
            program()
                .receive(
                    frame(&hello_of(agent, "a server", secret)),
                    door,
                    the_secret,
                )
                .expect("read")
        };
        for asks in [false, true] {
            let mut door = Door::closed();
            door.set_asks(asks);
            assert!(!door.is_detached(&agent, &server));
            door.set_detached(&agent, &server);
            assert!(door.is_detached(&agent, &server));
            for secret in ["open sesame", "a grant", ""] {
                let judged = outcome(&door, "an agent", secret);
                if asks {
                    assert!(
                        matches!(judged, FromTool::Ask { .. }),
                        "{secret}: {judged:?}"
                    );
                } else {
                    assert!(
                        matches!(&judged, FromTool::Refused { reason, .. } if reason.contains("detached this agent")),
                        "{secret}: {judged:?}"
                    );
                }
            }
            for (agent, secret) in [("an agent", "a pass"), ("another agent", "open sesame")] {
                let judged = outcome(&door, agent, secret);
                assert!(
                    matches!(
                        judged,
                        FromTool::Welcomed {
                            level: Level::Everything,
                            ..
                        }
                    ),
                    "{agent}, {secret}: {judged:?}"
                );
            }
        }
        let mut door = Door::asking();
        door.set_detached(&agent, &server);
        door.granted(&agent, &server);
        assert!(matches!(
            outcome(&door, "an agent", "a grant"),
            FromTool::Welcomed {
                level: Level::Act,
                ..
            }
        ));
        assert!(matches!(
            outcome(&door, "an agent", "open sesame"),
            FromTool::Ask { .. }
        ));
        door.set_detached(&agent, &server);
        assert!(
            matches!(outcome(&door, "an agent", "a grant"), FromTool::Ask { .. }),
            "detached again, its grant counts no more"
        );
    }

    /// An agent that the person lets look alone is welcomed to look, whatever its secret proves;
    /// a grant welcomes at its own level.
    #[test]
    fn a_hello_is_welcomed_at_the_level_that_its_secret_proves_or_to_look() {
        let mut door = Door::asking();
        let welcomed = |door: &Door, secret: &str| {
            let judged = program()
                .receive(
                    frame(&hello_of("an agent", "a server", secret)),
                    door,
                    the_secret,
                )
                .expect("read");
            match judged {
                FromTool::Welcomed { level, .. } => level,
                other => panic!("welcomed, not {other:?}"),
            }
        };
        assert_eq!(welcomed(&door, "open sesame"), Level::Everything);
        assert_eq!(welcomed(&door, "a grant"), Level::Act);
        door.set_looks_only(
            &Named::new("an agent", ""),
            &Named::new("a server", ""),
            true,
        );
        assert_eq!(welcomed(&door, "open sesame"), Level::Look);
        assert_eq!(welcomed(&door, "a grant"), Level::Look);
        assert_eq!(welcomed(&door, "a pass"), Level::Everything, "the person's");
    }

    /// The words of the levels are read back, and an unknown one names none: a tool reads the
    /// welcome of a later program still.
    #[test]
    fn a_level_is_read_by_its_word() {
        for level in [Level::Look, Level::Act, Level::Everything] {
            assert_eq!(Level::from_word(&level.to_string()), Some(level));
        }
        assert_eq!(Level::from_word("propose"), None);
        assert_eq!(Level::from_word("Look"), None);
    }

    /// A door that asks no one refuses a hello without the token, naming what it lacks, a grant
    /// among them, and asks nothing; a door that asks welcomes a grant, and the token always.
    #[test]
    fn a_closed_door_welcomes_the_token_alone() {
        let door = Door::closed();
        assert!(!door.asks());
        let (mut refused, outcome) = judged(&door, "an agent", "a server");
        assert!(
            matches!(&outcome, FromTool::Refused { reason, .. } if reason.contains("no one but the tool")),
            "{outcome:?}"
        );
        assert!(!refused.asking());
        assert!(matches!(
            refused.refuse_asked(&mut Door::closed()),
            Err(AgentError::OutOfTurn(_))
        ));
        for (door, secret, welcomed) in [
            (Door::closed(), "open sesame", true),
            (Door::closed(), "a grant", false),
            (Door::closed(), "guess", false),
            (Door::asking(), "open sesame", true),
            (Door::asking(), "a grant", true),
        ] {
            let mut program = program();
            let outcome = program
                .receive(
                    frame(&hello_of("an agent", "a server", secret)),
                    &door,
                    the_secret,
                )
                .expect("read");
            assert_eq!(
                matches!(outcome, FromTool::Welcomed { .. }),
                welcomed,
                "{secret}: {outcome:?}"
            );
        }
    }
}
