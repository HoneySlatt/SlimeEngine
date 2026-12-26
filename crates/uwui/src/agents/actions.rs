//! The answers to the family of the declared actions, `uwui_agent::actions`: what an agent lists of
//! the actions that a program declares ([`Actions`]), and runs by their names
//! (`docs/adr/0386-agents-list-and-run-the-declared-actions-by-a-family-of-their-own.md`).
//!
//! What a program tells of its actions is its [`Offer`], from which [`list`] makes a page and
//! [`called`] judges a call: an interface gives its own ([`Offer::of`]), and a program that runs
//! actions without an interface, or that knows what came of them, makes one. [`run`] gives an
//! interface the action that an agent asks, as a person's shortcut does; a program that runs it by
//! itself asks [`barred`] first, for what its interface keeps for the person.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::{Map, Value as Json, json};
use uwui_agent::Fault;
use uwui_agent::actions::{ActionSummary, FAMILY, GIVEN, Reply, Request};
use uwui_agent::page::{Listing, Page, Pager, cut};

use super::{ASKS_PERSON, refused};
use crate::action::{Action, ActionKind, Origin};
use crate::declaration::{
    Actions, Asks, Call, CallError, Declaration, MAX_NAME, ParameterKind, Value,
};
use crate::host::TargetId;
use crate::tree::{ElementId, Ui};

/// Why an action that needs the program's window cannot run in a run without one, as a list says it.
const NEEDS_WINDOW: &str =
    "it works on what the program's window shows, and this run has no window";

/// What a program tells agents of its actions.
#[derive(Clone, Debug)]
pub struct Offer<'a> {
    /// The actions that it declares.
    pub actions: &'a Actions,
    /// Whether this run of the program has a window, without which some do not run
    /// ([`Declaration::in_the_window`]).
    pub windowed: bool,
    /// Why some cannot run now, by their names, as the program knows it: `nothing is open`.
    pub unavailable: HashMap<String, String>,
}

impl<'a> Offer<'a> {
    /// What the interface `ui` tells of its program's: what the program declared to it
    /// ([`Ui::set_actions`]) and said that cannot run ([`Ui::set_unavailable`]).
    pub fn of(ui: &'a Ui) -> Self {
        Self {
            actions: ui.actions(),
            windowed: true,
            unavailable: ui.all_unavailable().clone(),
        }
    }

    /// Why no agent runs `declared` now; none for what it may run, and for what is the person's
    /// alone, which [`ActionSummary::asks`] says.
    fn why_not(&self, declared: &Declaration) -> Option<String> {
        match self
            .actions
            .allowed(declared.name(), Origin::default(), self.windowed)
        {
            // Said of the action that the line names, so that a tool gathers those barred alike.
            Err(CallError::NeedsWindow(_)) => Some(NEEDS_WINDOW.to_owned()),
            Err(error) => Some(error.to_string()),
            Ok(_) => self.unavailable.get(declared.name()).cloned(),
        }
    }

    /// A number that another set of actions, or other names in it, changes, which its cursors carry.
    fn number(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        for declared in self.actions {
            declared.name().hash(&mut hasher);
        }
        hasher.finish()
    }
}

/// The answer of `ui` to `request` of the agent of the session numbered `agent`: [`list`] of its own
/// [`Offer`], a page within `page` and `time_up`, or [`run`].
///
/// # Errors
///
/// As [`list`] and [`run`]; a [`Fault`] of the code `NO_METHOD` for a request that the family gained
/// and that uwui does not answer yet.
pub fn answer(
    ui: &mut Ui,
    request: &Request,
    agent: u64,
    page: Page,
    time_up: impl FnMut() -> bool,
) -> Result<Reply, Fault> {
    match request {
        Request::List {
            text,
            cursor,
            limit,
            bytes,
        } => {
            let page = page.within(*limit, *bytes);
            list(&Offer::of(ui), text, cursor.as_deref(), page, time_up)
        }
        Request::Run {
            name,
            arguments,
            target,
        } => run(ui, name, arguments, *target, agent),
        _ => Err(Fault::new(
            Fault::NO_METHOD,
            "the program does not answer this request of its actions yet",
        )),
    }
}

/// A page, within `page` and `time_up` ([`Pager`]), of the actions of `offer` whose name, label,
/// description or family holds `text`, whatever its case: [`Reply::Actions`]. A label and a
/// description are cut to fit the page; the schema of an action's arguments is given whole.
///
/// # Errors
///
/// A [`Fault`] of the code `STALE` for a cursor of another process or of another set of actions, and
/// `BAD_PARAMS` for one that does not read, or of another text.
pub fn list(
    offer: &Offer<'_>,
    text: &str,
    cursor: Option<&str>,
    page: Page,
    time_up: impl FnMut() -> bool,
) -> Result<Reply, Fault> {
    let wanted = text.to_lowercase();
    let listing = Listing {
        list: FAMILY,
        filter: &wanted,
    };
    let maker = offer.number();
    let start = match cursor {
        None => 0,
        Some(cursor) => match listing.place(cursor, page.program, maker)?[..] {
            [place] => usize::try_from(place).unwrap_or(usize::MAX),
            _ => {
                return Err(Fault::new(
                    Fault::BAD_PARAMS,
                    "the cursor is not one of this list",
                ));
            }
        },
    };
    let mut pager = Pager::new(page, time_up);
    let mut actions = Vec::new();
    let mut next = None;
    for (place, declared) in offer.actions.iter().enumerate().skip(start) {
        if !pager.visit() {
            next = Some(place);
            break;
        }
        let holds = |told: &str| told.to_lowercase().contains(&wanted);
        let told = [
            declared.name(),
            declared.label(),
            declared.description(),
            declared.family(),
        ];
        if !told.into_iter().any(holds) {
            continue;
        }
        let summary = summary(offer, declared, page.text_bytes());
        if !pager.take(&summary) {
            next = Some(place);
            break;
        }
        actions.push(summary);
    }
    let name = |declared: Option<&Declaration>| declared.map(|way| way.name().to_owned());
    Ok(Reply::Actions {
        actions,
        next: next.map(|place| listing.cursor(page.program, maker, &[place as u64])),
        undo: name(offer.actions.undo()),
        redo: name(offer.actions.redo()),
    })
}

/// `declared` as agents list it, its label and its description of at most `bytes` of JSON each.
fn summary(offer: &Offer<'_>, declared: &Declaration, bytes: usize) -> ActionSummary {
    let fitted = |text: &str| {
        let mut text = text.to_owned();
        cut(&mut text, bytes);
        text
    };
    ActionSummary {
        name: declared.name().to_owned(),
        label: fitted(declared.label()),
        description: fitted(declared.description()),
        family: declared.family().to_owned(),
        parameters: schema(declared),
        asks: match declared.asks() {
            Asks::Person => "person",
            Asks::Act => "act",
        }
        .to_owned(),
        undoable: declared.is_undoable(),
        unavailable: offer.why_not(declared),
    }
}

/// The JSON Schema of the arguments of `declared`, which [`called`] reads; none for an action that
/// takes none.
fn schema(declared: &Declaration) -> Option<Json> {
    let parameters = declared.parameters();
    if parameters.is_empty() {
        return None;
    }
    let mut properties = Map::new();
    for parameter in parameters {
        let mut property = match parameter.kind() {
            ParameterKind::Text => json!({ "type": "string" }),
            ParameterKind::Path => json!({ "type": "string", "format": "path" }),
            ParameterKind::Whole => json!({ "type": "integer" }),
            ParameterKind::Number => json!({ "type": "number" }),
            // What a person reads for a choice, where it says more than its value.
            ParameterKind::OneOf(choices)
                if choices
                    .iter()
                    .any(|choice| choice.label() != choice.value()) =>
            {
                let choices: Vec<Json> = choices
                    .iter()
                    .map(|choice| json!({ "const": choice.value(), "title": choice.label() }))
                    .collect();
                json!({ "type": "string", "oneOf": choices })
            }
            ParameterKind::OneOf(choices) => {
                let values: Vec<&str> = choices.iter().map(|choice| choice.value()).collect();
                json!({ "type": "string", "enum": values })
            }
        };
        if !parameter.description().is_empty() {
            property["description"] = json!(parameter.description());
        }
        properties.insert(parameter.name().to_owned(), property);
    }
    let required: Vec<&str> = parameters.iter().map(|each| each.name()).collect();
    Some(json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    }))
}

/// The call of the action `name` of `offer` with `arguments`, by their parameters' names, that an
/// agent asks.
///
/// # Errors
///
/// A [`Fault`] of the code `REFUSED`, never `NOT_ALLOWED`, which would send the agent to ask the
/// person for a higher level: for an action that the program does not declare, the person's alone,
/// one that needs the window of a run without one, one that cannot run now, and arguments that do
/// not fit its parameters. None of its words holds an argument's value.
pub fn called(
    offer: &Offer<'_>,
    name: &str,
    arguments: &BTreeMap<String, Json>,
) -> Result<Call, Fault> {
    // Whichever agent: what an action asks is the same of each. No name is longer than the longest.
    let shown: String = name.chars().take(MAX_NAME).collect();
    let refuse = |error: CallError| refused(error.to_string());
    let declared = offer
        .actions
        .allowed(&shown, Origin::Agent(0), offer.windowed)
        .map_err(refuse)?;
    if let Some(why) = offer.unavailable.get(declared.name()) {
        return Err(refused(format!("`{shown}` cannot run now: {why}")));
    }
    let mut values = Vec::with_capacity(arguments.len());
    for (argument, value) in arguments {
        let parameter = declared
            .parameters()
            .iter()
            .find(|parameter| parameter.name() == argument);
        let value = match (parameter, read(value)) {
            (Some(parameter), None) => return Err(refuse(parameter.wrong(&shown))),
            // An argument that no parameter takes is refused by its name, whatever its value.
            (None, None) => Value::Whole(0),
            (_, Some(value)) => value,
        };
        let argument: String = argument.chars().take(MAX_NAME).collect();
        values.push((argument, value));
    }
    offer.actions.call(&shown, values).map_err(refuse)
}

/// The largest whole number below which an `f64` holds each one.
const MOST_WHOLE: f64 = 9_007_199_254_740_992.0;

/// `value` as a call gives one: a number without a fraction whole, as JSON tells `2.0` from `2` no
/// more than its schema does; none for what no parameter takes.
fn read(value: &Json) -> Option<Value> {
    match value {
        Json::String(text) => Some(Value::Text(text.clone())),
        Json::Number(number) => {
            if let Some(whole) = number.as_i64() {
                return Some(Value::Whole(whole));
            }
            let number = number.as_f64()?;
            Some(if number.fract() == 0.0 && number.abs() <= MOST_WHOLE {
                Value::Whole(number as i64)
            } else {
                Value::Number(number)
            })
        }
        _ => None,
    }
}

/// The target of `ui` on which an agent asks to run the action `name`, `target` or else the active
/// one, and the element that says so where one is asked; or why no agent runs `name` there now:
/// the person is asked whether an agent may drive the program, an element that is the person's alone
/// runs the action, or the interface shows nothing on that target.
///
/// # Errors
///
/// A [`Fault`] of the code `REFUSED`.
pub fn barred(ui: &Ui, name: &str, target: Option<u32>) -> Result<Option<ElementId>, Fault> {
    let on = target.map_or_else(|| ui.active_target(), TargetId);
    if ui.asks_person(on) || ui.asks_person(ui.active_target()) {
        return Err(refused(ASKS_PERSON));
    }
    if ui.guards_action(name) {
        return Err(refused(format!(
            "`{name}` is what the window asks of the person now: no agent runs it meanwhile"
        )));
    }
    let Some(target) = target else {
        return Ok(None);
    };
    let shown = ui.roots_on(on).into_iter();
    shown
        .into_iter()
        .find(|&root| !ui.is_persons(root) && !ui.is_guarded(root))
        .map(Some)
        .ok_or_else(|| refused(format!("the program shows no window numbered {target}")))
}

/// Gives the program of `ui` the action `name` with `arguments`, on `target`, that the agent of the
/// session numbered `agent` asks, as a person's shortcut does: an action of the kind
/// [`ActionKind::Run`], of [`Origin::Agent`], which the program takes with the others. It is
/// [`GIVEN`]: what came of it is the program's to show.
///
/// # Errors
///
/// As [`called`] and [`barred`].
pub fn run(
    ui: &mut Ui,
    name: &str,
    arguments: &BTreeMap<String, Json>,
    target: Option<u32>,
    agent: u64,
) -> Result<Reply, Fault> {
    let call = called(&Offer::of(ui), name, arguments)?;
    let element = barred(ui, call.name(), target)?;
    ui.act(Action {
        element,
        kind: ActionKind::Run(call),
        origin: Origin::Agent(agent),
    });
    Ok(Reply::ran(GIVEN))
}
