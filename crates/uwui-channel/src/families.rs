//! The families that a host serves, read into its own types.

use uwui_agent::{AgentError, Family, Fault, Value};

use crate::error::ChannelError;

/// The families of requests that a host serves through the channel, each at its version, and how
/// their messages read into the host's own types and are written from them. The listener and the
/// client are generic over it: the engine's families are `slime-channel`'s, the interface's is
/// `uwui_agent::interface`'s (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
///
/// The type that implements it is a name and holds nothing: the channel never makes one.
pub trait Families: 'static {
    /// A request of the families, read on a connection's thread before the host takes it.
    type Request: Send + 'static;
    /// What the host answers to a request, written on the connection's own thread.
    type Reply: Send + 'static;
    /// What the host tells a connection that subscribed to it.
    type Event: Send + 'static;

    /// The families served, each at its version, with the names of the events that it declares:
    /// a tool and a program that speak another version of one refuse that family alone, and the
    /// rest is served (`docs/adr/0246-one-core-for-agents-cut-in-five-a-session-without-input-or-output.md`).
    const FAMILIES: &'static [(&'static str, u32, &'static [&'static str])];

    /// The request that `method`, `family/name`, of `family` and `params` make.
    ///
    /// # Errors
    ///
    /// The fault that answers it: [`Fault::NO_METHOD`] for a method that the family does not hold,
    /// [`Fault::BAD_PARAMS`] for parameters that do not read.
    fn read_request(family: &str, method: &str, params: Value) -> Result<Self::Request, Fault>;

    /// The method and the parameters that carry `request`.
    ///
    /// # Errors
    ///
    /// When it is not written so, as a request whose family a tool sends at the core's level
    /// ([`Client::send_call`](crate::Client::send_call)): the reason, which the client gives as
    /// it sends nothing.
    fn write_request(request: &Self::Request) -> Result<(String, Value), ChannelError>;

    /// The outcome that carries `reply`: a value, or a fault of its code.
    ///
    /// # Errors
    ///
    /// When it cannot be written as JSON: the listener answers the request with the core's
    /// fault [`Fault::REFUSED`], saying why.
    fn write_reply(reply: &Self::Reply) -> Result<Result<Value, Fault>, AgentError>;

    /// How many bytes of JSON `reply` writes, as [`Families::write_reply`] writes it: what the
    /// listener counts of an answer that waits to be written.
    fn reply_size(reply: &Self::Reply) -> usize;

    /// The reply that an answer's `outcome` carries, a fault included.
    ///
    /// # Errors
    ///
    /// [`ChannelError::Malformed`] for a value that reads as no reply.
    fn read_reply(outcome: Result<Value, Fault>) -> Result<Self::Reply, ChannelError>;

    /// The method and the parameters that carry `event`.
    ///
    /// # Errors
    ///
    /// When it cannot be written as JSON: the event is logged, and not written.
    fn write_event(event: &Self::Event) -> Result<(String, Value), AgentError>;

    /// The event that `method` and `params` make.
    ///
    /// # Errors
    ///
    /// Why none: an event of a later version of its family is not one of the client's, and is
    /// dropped.
    fn read_event(method: &str, params: Value) -> Result<Self::Event, Fault>;

    /// [`Families::FAMILIES`], as the core's session names them.
    fn families() -> Vec<Family> {
        Self::FAMILIES
            .iter()
            .map(|&(name, version, _)| Family::new(name, version))
            .collect()
    }

    /// The events that [`Families::FAMILIES`] declare, as the core's session names them:
    /// `play/time`.
    fn events() -> Vec<String> {
        Self::FAMILIES
            .iter()
            .flat_map(|&(family, _, events)| {
                events.iter().map(move |name| format!("{family}/{name}"))
            })
            .collect()
    }
}

/// The tests' families: a host's own, `play` and `editing`, of a few requests, and the
/// interface's, as a host on uwui serves them.
#[cfg(test)]
pub(crate) mod testing {
    use serde::{Deserialize, Serialize};
    use uwui_agent::{AgentError, Fault, Value, interface};

    use super::Families;
    use crate::error::ChannelError;

    /// The tests' families.
    pub(crate) struct Test;

    /// A request of the tests' families.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "method", content = "params")]
    pub(crate) enum Request {
        #[serde(rename = "play/state")]
        State,
        #[serde(rename = "play/pause")]
        Pause,
        #[serde(rename = "play/resume")]
        Resume,
        #[serde(rename = "play/step")]
        Step { steps: u32 },
        #[serde(rename = "play/capture")]
        Capture { view: String },
        #[serde(rename = "play/apply")]
        Apply { commands: Vec<String> },
        /// Crosses as the request of `editing` that it holds.
        #[serde(skip)]
        Edit { edit: Edit },
        /// Crosses as the request of the interface's family that it holds.
        #[serde(skip)]
        Interface { request: interface::Request },
    }

    /// A request of `editing`.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "method", content = "params")]
    pub(crate) enum Edit {
        #[serde(rename = "editing/undo")]
        Undo,
    }

    /// A reply of the tests' families.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "reply", rename_all = "snake_case")]
    pub(crate) enum Reply {
        Done,
        Failed {
            code: i64,
            message: String,
        },
        Image {
            width: u32,
            height: u32,
        },
        Report {
            text: String,
        },
        /// Crosses as the reply of the interface's family that it holds.
        #[serde(skip)]
        Interface {
            reply: interface::Reply,
        },
    }

    impl Reply {
        pub(crate) fn refused(message: impl Into<String>) -> Self {
            Self::Failed {
                code: Fault::REFUSED,
                message: message.into(),
            }
        }
    }

    /// An event of the tests' families.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "method", content = "params")]
    pub(crate) enum Event {
        #[serde(rename = "play/time")]
        Time(Time),
    }

    impl Event {
        pub(crate) const TIME: &'static str = "play/time";
    }

    /// How time stands, as [`Event::Time`] tells it.
    #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
    pub(crate) struct Time {
        pub(crate) paused: bool,
        pub(crate) speed: f64,
        pub(crate) held: bool,
    }

    impl Families for Test {
        type Request = Request;
        type Reply = Reply;
        type Event = Event;

        const FAMILIES: &'static [(&'static str, u32, &'static [&'static str])] = &[
            ("play", 1, &["time"]),
            ("editing", 3, &[]),
            (interface::FAMILY, interface::VERSION, interface::EVENTS),
        ];

        fn read_request(family: &str, method: &str, params: Value) -> Result<Request, Fault> {
            match family {
                "editing" => {
                    uwui_agent::read_call(method, params).map(|edit| Request::Edit { edit })
                }
                interface::FAMILY => uwui_agent::read_call(method, params)
                    .map(|request| Request::Interface { request }),
                _ => uwui_agent::read_call(method, params),
            }
        }

        fn write_request(request: &Request) -> Result<(String, Value), ChannelError> {
            Ok(match request {
                Request::Edit { edit } => uwui_agent::call(edit)?,
                Request::Interface { .. } => {
                    return Err(ChannelError::Session(AgentError::Unwritable(
                        "a request of the interface's family is sent with `Client::send_call`"
                            .into(),
                    )));
                }
                request => uwui_agent::call(request)?,
            })
        }

        fn write_reply(reply: &Reply) -> Result<Result<Value, Fault>, AgentError> {
            Ok(match reply {
                Reply::Failed { code, message } => Err(Fault::new(*code, message.clone())),
                Reply::Interface { reply } => Ok(uwui_agent::write(reply)?),
                reply => Ok(uwui_agent::write(reply)?),
            })
        }

        fn reply_size(reply: &Reply) -> usize {
            match reply {
                Reply::Interface { reply } => uwui_agent::json_size(reply),
                reply => uwui_agent::json_size(reply),
            }
        }

        fn read_reply(outcome: Result<Value, Fault>) -> Result<Reply, ChannelError> {
            match outcome {
                Ok(value) => uwui_agent::read(value).map_err(|fault| {
                    ChannelError::Malformed(format!(
                        "a reply that does not read: {}",
                        fault.message
                    ))
                }),
                Err(fault) => Ok(Reply::Failed {
                    code: fault.code,
                    message: fault.message,
                }),
            }
        }

        fn write_event(event: &Event) -> Result<(String, Value), AgentError> {
            uwui_agent::call(event)
        }

        fn read_event(method: &str, params: Value) -> Result<Event, Fault> {
            uwui_agent::read_call(method, params)
        }
    }
}
