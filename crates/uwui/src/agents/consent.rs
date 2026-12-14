//! The prompt that asks the person whether an agent may drive the program, and the mark that names
//! the agents attached
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
//!
//! Both are roots of the person's alone ([`RootSettings::person`](crate::tree::RootSettings::person)): above the program's roots, out
//! of every agent's reach, their elements taking no action in their first half second. The host
//! shows them; the program reads its actions as it does its own, and gives each to
//! [`Prompt::answer`] and [`Mark::answer`], which read a person's press alone. What an agent names
//! itself is shown as text cut and cleaned ([`shown_name`]): it may say anything.
//!
//! Their own styles lay them out; the host's look gives them their colours by their classes,
//! `agents-prompt`, `agents-prompt-panel`, `agents-mark` and `agents-mark-panel`.

use uwui_agent::{Agent, Named};

use crate::action::{Action, ActionKind, Origin};
use crate::host::TargetId;
use crate::style::{Align, Dimension, FlexDirection, Justify, StyleBuilder};
use crate::tree::{Element, ElementId, Ui};

/// The most characters of a name that the prompt and the mark show; a longer one is cut, and
/// marked so.
pub const SHOWN_NAME: usize = 64;

/// The person's answer to the prompt ([`Prompt::answer`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Consent {
    /// *Allow this time*: welcomed for this session.
    Once,
    /// *Always allow this agent*: welcomed, and given a grant that lets it in again in a later
    /// run without a prompt.
    Always,
    /// *Refuse*: refused, and refused without asking for the rest of the run.
    Refused,
}

/// The prompt that asks the person whether an agent may drive the program: a person's root,
/// modal on its target, that names the agent and its client as they name themselves and the
/// executable that the system names, with *Allow this time*, *Always allow this agent* and
/// *Refuse*. No button holds the focus as it opens, and none acts in its first half second.
#[derive(Debug)]
pub struct Prompt {
    root: ElementId,
    once: ElementId,
    always: ElementId,
    refuse: ElementId,
}

impl Prompt {
    /// Asks the person on `target` whether `agent` may drive `program`.
    ///
    /// # Panics
    ///
    /// If `target` was removed ([`Ui::remove_target`]), as [`Ui::add_root`] does.
    pub fn open(ui: &mut Ui, target: TargetId, program: &str, agent: &Agent) -> Self {
        // What lies below the prompt takes no input: the class `modal` lets a style sheet dim it,
        // as below a modal layer.
        let element = Element::container()
            .class("modal")
            .class("agents-prompt")
            .style(|s| {
                s.direction(FlexDirection::Column)
                    .justify(Justify::Center)
                    .align_items(Align::Center)
            });
        let root = ui.add_person_root("agents-prompt", true, target, element);
        let executable = agent
            .executable
            .as_deref()
            .map_or_else(|| "unknown to the system".to_owned(), shown_name);
        let lines = [
            format!("An agent asks to drive {}", shown_name(program)),
            format!("Agent: “{}”", named(&agent.agent)),
            format!("Through: “{}”", named(&agent.client)),
            format!("Program that connected: {executable}"),
            "The agent names itself: only the program that connected is the system's.".to_owned(),
        ];
        // Each button's id, once built: the root's until then.
        let [mut once, mut always, mut refuse] = [root; 3];
        ui.build(root, 0, |children| {
            let panel = Element::container()
                .class("agents-prompt-panel")
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .padding(16.0)
                        .gap(8.0)
                        .max_width(Dimension::Pixels(560.0))
                });
            children.add("panel", panel.named("Agent asks to drive"), |children| {
                let keys = ["title", "agent", "client", "executable", "note"];
                for (key, line) in keys.into_iter().zip(lines) {
                    children.add(key, Element::label(line), |_| {});
                }
                let row = Element::container().style(|s| {
                    s.direction(FlexDirection::Row)
                        .justify(Justify::End)
                        .gap(8.0)
                });
                children.add("buttons", row, |children| {
                    let mut button = |key: &str, label: &str| {
                        children.add(key, Element::button(label).style(target_size), |_| {})
                    };
                    once = button("allow-once", "Allow this time");
                    always = button("allow-always", "Always allow this agent");
                    refuse = button("refuse", "Refuse");
                });
            });
        });
        Self {
            root,
            once,
            always,
            refuse,
        }
    }

    /// The root of the prompt.
    pub fn root(&self) -> ElementId {
        self.root
    }

    /// The person's answer that `action` gives, a press of one of the prompt's buttons by the
    /// person; none for any other action, an agent's above all.
    pub fn answer(&self, action: &Action) -> Option<Consent> {
        if action.origin != Origin::Person || action.kind != ActionKind::Press {
            return None;
        }
        let element = action.element?;
        [
            (self.once, Consent::Once),
            (self.always, Consent::Always),
            (self.refuse, Consent::Refused),
        ]
        .into_iter()
        .find_map(|(button, consent)| (button == element).then_some(consent))
    }

    /// Takes the prompt away, once answered, or once the agent that it asks about left.
    pub fn close(self, ui: &mut Ui) {
        ui.remove(self.root);
    }
}

/// An agent attached, as the mark names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attached {
    /// The agent.
    pub agent: Agent,
    /// Whether the person granted it always ([`Consent::Always`]): the mark offers to forget it.
    pub granted: bool,
}

/// What the person asks of the mark ([`Mark::answer`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkChoice {
    /// *Detach*: the agent of the session numbered so is let go.
    Detach(u64),
    /// *Forget this agent*: the agent of the session numbered so is let go, and its grant
    /// forgotten.
    Forget(u64),
}

/// The mark that names each agent attached while one is, with *Detach*, and *Forget this agent*
/// for one that the person granted always: a person's root at the top end of its target, which
/// lets the pointer through where it shows nothing. Still: it moves under no preference.
#[derive(Debug, Default)]
pub struct Mark {
    root: Option<ElementId>,
    /// Each row's session, its *Detach*, and its *Forget this agent* if it has one.
    rows: Vec<(u64, ElementId, Option<ElementId>)>,
    /// What the mark shows, so that the same agents build nothing again.
    shown: Vec<Attached>,
    /// The revision of its build, raised as it shows other agents.
    revision: u64,
}

impl Mark {
    /// A mark that shows nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows `attached` on `target`, each numbered where two give one name, in their order; takes
    /// the mark away when none is. The mark's root stays while an agent is attached, so that its
    /// first half second without actions is counted once.
    pub fn show(&mut self, ui: &mut Ui, target: TargetId, attached: &[Attached]) {
        if attached.is_empty() {
            if let Some(root) = self.root.take() {
                ui.remove(root);
            }
            self.rows.clear();
            self.shown.clear();
            return;
        }
        if self.root.is_some() && self.shown == attached {
            return;
        }
        let root = match self.root {
            Some(root)
                if ui
                    .root_settings(root)
                    .is_some_and(|root| root.target == target) =>
            {
                root
            }
            _ => {
                if let Some(root) = self.root.take() {
                    ui.remove(root);
                }
                let element = Element::container().class("agents-mark").style(|s| {
                    s.direction(FlexDirection::Column)
                        .align_items(Align::End)
                        .justify(Justify::Start)
                });
                let root = ui.add_person_root("agents-mark", false, target, element);
                self.root = Some(root);
                root
            }
        };
        let names = numbered(attached);
        let mut rows = Vec::new();
        self.revision += 1;
        ui.build(root, self.revision, |children| {
            let panel = Element::container()
                .class("agents-mark-panel")
                .style(|s| s.direction(FlexDirection::Column).padding(8.0).gap(4.0));
            children.add("panel", panel.named("Agents attached"), |children| {
                for (each, name) in attached.iter().zip(&names) {
                    let row = Element::container().style(|s| {
                        s.direction(FlexDirection::Row)
                            .gap(8.0)
                            .align_items(Align::Center)
                    });
                    let session = each.agent.session;
                    children.add(session, row, |children| {
                        children.add(
                            "name",
                            Element::label(format!("Agent attached: {name}")),
                            |_| {},
                        );
                        let detach = children.add(
                            "detach",
                            Element::button("Detach")
                                .named(format!("Detach {name}"))
                                .style(target_size),
                            |_| {},
                        );
                        let forget = each.granted.then(|| {
                            children.add(
                                "forget",
                                Element::button("Forget this agent")
                                    .named(format!("Forget {name}"))
                                    .style(target_size),
                                |_| {},
                            )
                        });
                        rows.push((session, detach, forget));
                    });
                }
            });
        });
        self.rows = rows;
        self.shown = attached.to_vec();
    }

    /// The root of the mark, while it shows.
    pub fn root(&self) -> Option<ElementId> {
        self.root
    }

    /// What the person asks by `action`, a press of one of the mark's buttons by the person; none
    /// for any other action, an agent's above all.
    pub fn answer(&self, action: &Action) -> Option<MarkChoice> {
        if action.origin != Origin::Person || action.kind != ActionKind::Press {
            return None;
        }
        let element = action.element?;
        self.rows.iter().find_map(|&(session, detach, forget)| {
            if element == detach {
                Some(MarkChoice::Detach(session))
            } else if Some(element) == forget {
                Some(MarkChoice::Forget(session))
            } else {
                None
            }
        })
    }
}

/// A button's smallest size, whatever its label: a target that a pointer or a finger reaches at
/// once, as large as the platforms' guides ask, 32 logical pixels high.
fn target_size(s: StyleBuilder) -> StyleBuilder {
    s.min_width(Dimension::Pixels(96.0))
        .min_height(Dimension::Pixels(32.0))
}

/// `named` as the prompt shows it: its name, then its version where it gives one, each cleaned
/// ([`shown_name`]).
fn named(named: &Named) -> String {
    if named.version.is_empty() {
        shown_name(&named.name)
    } else {
        format!("{} {}", shown_name(&named.name), shown_name(&named.version))
    }
}

/// The names of `attached` as the mark shows them, cleaned ([`shown_name`]), each followed by its
/// number among those of one name, `(2)`, where two or more give it.
fn numbered(attached: &[Attached]) -> Vec<String> {
    let names: Vec<String> = attached
        .iter()
        .map(|each| shown_name(&each.agent.agent.name))
        .collect();
    names
        .iter()
        .enumerate()
        .map(|(at, name)| {
            if names.iter().filter(|other| *other == name).count() < 2 {
                return name.clone();
            }
            let number = names[..=at].iter().filter(|other| *other == name).count();
            format!("{name} ({number})")
        })
        .collect()
}

/// `text`, a name that an agent or the system gives, as the prompt and the mark show it: without
/// the characters that control a line or the direction of text, which could make it pass for
/// another or reorder what stands around it, cut to [`SHOWN_NAME`] characters and marked `…` when
/// cut; `(no name)` when nothing is left.
pub fn shown_name(text: &str) -> String {
    let kept: Vec<char> = text
        .chars()
        .filter(|&c| !c.is_control() && !directional(c))
        .collect();
    let kept: String = if kept.len() > SHOWN_NAME {
        kept[..SHOWN_NAME - 1]
            .iter()
            .chain(std::iter::once(&'…'))
            .collect()
    } else {
        kept.into_iter().collect()
    };
    let trimmed = kept.trim();
    if trimmed.is_empty() {
        "(no name)".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Whether `c` is one of Unicode's marks and controls of direction, or a character that shows
/// nothing and joins or parts others, which a name could hide behind.
fn directional(c: char) -> bool {
    matches!(
        c,
        '\u{061C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FEFF}'
    )
}
