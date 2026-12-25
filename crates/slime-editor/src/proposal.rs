//! What agents propose: steps that change nothing until the person keeps them, tried on a copy of
//! the level's world that the viewports show
//! (`docs/adr/0377-an-agent-proposes-a-step-shown-on-a-copy-of-the-world-kept-whole-by-the-person-alone.md`).

use std::collections::{HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slime_channel::Agent;
use slime_reflect::Value;
use slime_world::{Command, Entity, Tick, World};

use crate::editor::{EditError, Editor};
use crate::history::Held;

/// The most characters of a proposal's title, and of the agent's words.
pub(crate) const MAX_TITLE: usize = 120;
pub(crate) const MAX_WORDS: usize = 2_000;

/// The most commands of a proposal, and the most bytes of their texts together.
pub(crate) const MAX_COMMANDS: usize = 1_024;
pub(crate) const MAX_BYTES: usize = 256 << 10;

/// The most entities that a proposal makes, deletes and changes, counted before each command is
/// applied: a few bytes of text place a prefab of thousands.
pub(crate) const MAX_ENTITIES: usize = 16_384;

/// How many of a proposal's commands the bar says one by one, the others counted.
const SAID: usize = 3;

/// The time that checking a proposal takes at most, past the copy of the world: the editor stands
/// still meanwhile.
const MAX_CHECK: Duration = Duration::from_millis(250);

/// How many times as long as a check took the next edits of agents wait after it: whatever agents
/// propose, checking it takes a fifth of the editor's time at most.
const RESTS: u32 = 4;

/// How many outcomes the editor keeps of each session, the oldest forgotten first.
const OUTCOMES: usize = 8;

/// What one command found of what it changes, before it was applied: what tells that the level
/// changed since the proposal was made.
#[derive(Clone, Debug, PartialEq)]
enum Before {
    /// A new entity: nothing was there.
    New,
    /// `count` entities, which it deletes: `what` names their root.
    Deleted { what: String, count: usize },
    /// A value, a component or a parent, which `what` names, `Light.intensity of yard/lamp 1`: its
    /// hash, and the value written, for a number, a text or a boolean.
    Held {
        what: String,
        hash: u64,
        value: Option<String>,
    },
}

/// What trying a proposal's commands on a copy of the level's world changed of it, gathered as
/// they apply ([`Editor::try_on`]).
#[derive(Debug, Default)]
pub(crate) struct Trial {
    /// The entities made, those deleted that the level held, and those changed.
    made: HashSet<Entity>,
    deleted: HashSet<Entity>,
    changed: HashSet<Entity>,
    /// The roots of what was made, and of what was deleted of the level.
    made_roots: Vec<Entity>,
    deleted_roots: Vec<Entity>,
    /// How many entities the commands made, deleted and changed, each time counted.
    counted: usize,
    before: Vec<Before>,
    /// What the first commands do, at most [`SAID`], as the person reads it.
    said: Vec<String>,
}

/// What a command is about to change, read before it is applied.
#[derive(Debug, Default)]
pub(crate) struct Expected {
    /// The entities that it deletes, its root first.
    deleted: Vec<Entity>,
    /// The value that it replaces, written, when it is a number, a text or a boolean.
    value: Option<String>,
    /// The entity's parent before it.
    parent: Option<Entity>,
}

impl Trial {
    /// Counts `more` entities, or refuses the proposal past [`MAX_ENTITIES`].
    fn count(&mut self, more: usize) -> Result<(), EditError> {
        self.counted = self.counted.saturating_add(more);
        if self.counted > MAX_ENTITIES {
            return Err(EditError::Proposal(format!(
                "it makes, deletes and changes more than {MAX_ENTITIES} entities: propose it in \
                 parts"
            )));
        }
        Ok(())
    }

    /// What `command` is about to change of `draft`, counted.
    pub(crate) fn expects(
        &mut self,
        draft: &World,
        command: &Command,
    ) -> Result<Expected, EditError> {
        let mut expected = Expected::default();
        let found = draft.find(command.entity());
        match command {
            Command::Place { prefab, .. } => self.count(prefab.len())?,
            Command::Delete { .. } => {
                let mut next: Vec<Entity> = found.into_iter().collect();
                while let Some(entity) = next.pop() {
                    self.count(1)?;
                    expected.deleted.push(entity);
                    next.extend(draft.children(entity));
                }
            }
            Command::SetProperty {
                component, path, ..
            } => {
                self.count(1)?;
                expected.value = found
                    .and_then(|entity| draft.component_value(entity, component))
                    .and_then(|value| value.get(path).and_then(written));
            }
            _ => {
                self.count(1)?;
                expected.parent = found.and_then(|entity| draft.parent(entity));
            }
        }
        Ok(expected)
    }

    /// Notes what `command`, just applied to `draft`, changed of it: `inverse` undoes it, and
    /// `expected` is what it found.
    pub(crate) fn applied(
        &mut self,
        draft: &World,
        command: &Command,
        inverse: &Held,
        expected: Expected,
    ) {
        let entity = draft.find(command.entity());
        if self.said.len() < SAID {
            self.said.push(done(command, expected.value.as_deref()));
        }
        let before = match command {
            Command::Create { .. } | Command::Place { .. } => {
                let mut next: Vec<Entity> = entity.into_iter().collect();
                self.made_roots.extend(entity);
                while let Some(entity) = next.pop() {
                    self.made.insert(entity);
                    next.extend(draft.children(entity));
                }
                Before::New
            }
            Command::Delete { .. } => {
                if let Some(root) = expected.deleted.first()
                    && !self.made.contains(root)
                {
                    self.deleted_roots.push(*root);
                }
                let count = expected.deleted.len();
                for entity in expected.deleted {
                    if !self.made.contains(&entity) {
                        self.deleted.insert(entity);
                    }
                }
                Before::Deleted {
                    what: named(command),
                    count,
                }
            }
            // Its rank changes with each sibling that the person adds: its parent alone counts.
            Command::Reparent { .. } => {
                self.changed.extend(entity);
                Before::Held {
                    what: named(command),
                    hash: hashed(
                        &expected
                            .parent
                            .and_then(|parent| draft.persistent_id(parent)),
                    ),
                    value: None,
                }
            }
            _ => {
                self.changed.extend(entity);
                let hash = match inverse {
                    Held::Text(text) => hashed(text),
                    Held::Restore(_) => 0,
                };
                Before::Held {
                    what: named(command),
                    hash,
                    value: expected.value,
                }
            }
        };
        self.before.push(before);
    }

    /// Every command applied to `draft`: what the later ones made of what the first ones did.
    pub(crate) fn ends(&mut self, draft: &World) {
        self.made_roots.retain(|&root| draft.contains(root));
        self.made.retain(|&entity| draft.contains(entity));
        let made = &self.made;
        self.changed
            .retain(|entity| draft.contains(*entity) && !made.contains(entity));
    }
}

/// What `command` changes, as the person reads it, on one line: `Light.intensity of yard/lamp 1`.
fn named(command: &Command) -> String {
    let entity = command.entity();
    let text = match command {
        Command::SetProperty {
            component, path, ..
        } if !path.is_empty() => format!("{component}.{path} of {entity}"),
        Command::SetProperty { component, .. }
        | Command::Insert { component, .. }
        | Command::Remove { component, .. } => format!("{component} of {entity}"),
        Command::Reparent { .. } => format!("parent of {entity}"),
        _ => entity.to_string(),
    };
    one_line(&text)
}

/// What `command` does, as the person reads it, on one line, `value` the one that it replaces if it
/// is written: `Light.intensity of yard/lamp 1: 400 → 500`, `deletes yard/gate`.
fn done(command: &Command, value: Option<&str>) -> String {
    let what = named(command);
    match command {
        Command::Create { .. } | Command::Place { .. } => format!("adds {what}"),
        Command::Delete { .. } => format!("deletes {what}"),
        Command::SetProperty { value: new, .. } => match (value, written(new)) {
            (Some(old), Some(new)) => format!("{what}: {old} → {new}"),
            _ => format!("changes {what}"),
        },
        Command::Insert { .. } => format!("adds {what}"),
        Command::Remove { .. } => format!("removes {what}"),
        Command::Reparent { entity, parent, .. } => {
            let parent = parent.as_ref().map(ToString::to_string);
            let [entity, parent] = [entity.to_string(), parent.unwrap_or_default()];
            format!("moves {} under {}", one_line(&entity), one_line(&parent))
        }
        Command::Restore(_) => format!("restores {what}"),
    }
}

/// The hash of `value`.
fn hashed(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// `value` written, if it is a number, a text or a boolean, on one line, cut.
fn written(value: &Value) -> Option<String> {
    let text = match value {
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::UInt(value) => value.to_string(),
        Value::F32(value) => value.to_string(),
        Value::F64(value) => value.to_string(),
        Value::Text(value) => one_line(value),
        _ => return None,
    };
    Some(text)
}

/// `text` on one line, cleaned and cut as an agent's name is shown.
pub(crate) fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    uwui::agents::consent::shown_name(&words.join(" "))
}

/// The most characters of an agent's words that the bar shows.
const SHOWN_WORDS: usize = 280;

/// An agent's words, `text`, as the bar shows them: one paragraph, each word cleaned as a name is,
/// cut past [`SHOWN_WORDS`] characters; empty for none.
pub(crate) fn paragraph(text: &str) -> String {
    let mut shown = String::new();
    let mut count = 0;
    for word in text.split_whitespace() {
        let length = word.chars().count();
        if count + length > SHOWN_WORDS {
            shown.push('…');
            break;
        }
        count += length + 1;
        if !shown.is_empty() {
            shown.push(' ');
        }
        shown.push_str(word);
    }
    uwui::agents::consent::shown_text(&shown)
}

/// What a proposal does to the level, counted by the editor on the copy: what the person answers.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Effects {
    pub(crate) deleted: usize,
    pub(crate) changed: usize,
    pub(crate) made: usize,
    /// What its first commands do, a sentence each, and how many commands follow them.
    pub(crate) first: Vec<String>,
    pub(crate) more: usize,
    /// What the level holds now that it did not as the proposal was made, of what it changes, a
    /// sentence each.
    pub(crate) moved: Vec<String>,
}

impl Effects {
    /// What it does, in the editor's own words, what it deletes first: `deletes 40001 entities,
    /// changes 3, adds 1`.
    pub(crate) fn said(&self) -> String {
        let mut said = Vec::new();
        for (verb, count) in [
            ("deletes", self.deleted),
            ("changes", self.changed),
            ("adds", self.made),
        ] {
            match (count, said.is_empty()) {
                (0, _) => {}
                (1, true) => said.push(format!("{verb} 1 entity")),
                (count, true) => said.push(format!("{verb} {count} entities")),
                (count, false) => said.push(format!("{verb} {count}")),
            }
        }
        if said.is_empty() {
            return "changes nothing".to_owned();
        }
        said.join(", ")
    }
}

/// What became of a proposal, or why it still waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Kept,
    Refused,
    /// A newer proposal of its session took its place.
    Replaced,
    /// It went with its session or its level: why.
    Gone(&'static str),
}

/// A step that an agent proposes, which waits for the person's answer.
#[derive(Debug)]
pub(crate) struct Proposal {
    /// Its number, given to no other in the run.
    pub(crate) id: u64,
    pub(crate) agent: Agent,
    pub(crate) title: String,
    /// What the agent says of it, shown as text alone.
    pub(crate) words: String,
    commands: Vec<String>,
    /// What each command found as the proposal was made, by the command's place.
    before: Vec<Before>,
    /// What it did when it was last tried.
    pub(crate) effects: Effects,
}

/// Which side of a proposal the viewports show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    /// The level as it is.
    Now,
    /// The level as the proposal would make it.
    Proposed,
}

/// The copy of the level's world that a proposal was tried on, and what the viewports mark.
#[derive(Debug)]
pub(crate) struct Draft {
    pub(crate) world: World,
    /// What the proposal changes and makes, in the copy; what it changes and deletes, in the level.
    pub(crate) proposed: Vec<Entity>,
    pub(crate) now: Vec<Entity>,
}

/// The person's look at a proposal.
#[derive(Debug)]
pub(crate) struct Look {
    /// The proposal's number.
    pub(crate) id: u64,
    pub(crate) side: Side,
    /// The world and its tick that `tried` was made from.
    pub(crate) level: (u64, Tick),
    /// The copy that the proposal was tried on, or why the level as it is now refuses it.
    pub(crate) tried: Result<Rc<Draft>, String>,
    /// Counted up each time that what the proposal does, or whether it can be done, changed: what
    /// the person answers.
    pub(crate) answer: u64,
    /// Whether the viewports showed what the proposal does, as `answer` counts it.
    pub(crate) seen: bool,
}

/// The proposals of the agents attached, one of each session at most, and what became of the last
/// ones.
#[derive(Debug)]
pub(crate) struct Proposals {
    /// The time that a check takes at most, [`MAX_CHECK`] but in tests, which no busy machine may
    /// decide.
    pub(crate) most: Duration,
    /// How many were made in the run.
    made: u64,
    /// Those that wait, the oldest first.
    waiting: Vec<Proposal>,
    /// What became of those that no longer do, each with its session, the oldest first.
    ended: VecDeque<(u64, u64, Outcome)>,
    look: Option<Look>,
    /// Counted up at each answer of a look, so that no two looks share one.
    answers: u64,
    /// Whether an agent's proposal was checked in this frame, and until when the next edits of
    /// agents wait.
    checked: bool,
    rests: Option<Instant>,
}

impl Default for Proposals {
    fn default() -> Self {
        Self {
            most: MAX_CHECK,
            made: 0,
            waiting: Vec::new(),
            ended: VecDeque::new(),
            look: None,
            answers: 0,
            checked: false,
            rests: None,
        }
    }
}

impl Proposals {
    /// Those that wait, the oldest first.
    pub(crate) fn waiting(&self) -> &[Proposal] {
        &self.waiting
    }

    /// The person's look, if one is open.
    pub(crate) fn look(&self) -> Option<&Look> {
        self.look.as_ref()
    }

    /// Whether the edits of agents wait, as one proposal was checked in this frame, or the check
    /// before took long.
    pub(crate) fn rest(&self) -> bool {
        self.checked || self.rests.is_some_and(|until| Instant::now() < until)
    }

    /// A frame of the editor went by.
    pub(crate) fn framed(&mut self) {
        self.checked = false;
    }

    /// Checks the step of `commands` that `agent` proposes under `title`, saying `words`, as a step
    /// is, on a copy of `world`, and keeps it for the person's answer, in place of the one of its
    /// session that waited. Gives its number.
    ///
    /// # Errors
    ///
    /// As [`Editor::try_on`]; [`EditError::Proposal`] for a title, words or commands past their
    /// bounds, and while the person looks at the one before of its session.
    pub(crate) fn propose(
        &mut self,
        editor: &mut Editor,
        world: &World,
        agent: Agent,
        (title, words, commands): (String, String, Vec<String>),
    ) -> Result<u64, EditError> {
        let refused = |why: String| Err(EditError::Proposal(why));
        for (what, text, most) in [("title", &title, MAX_TITLE), ("words", &words, MAX_WORDS)] {
            if text.chars().nth(most).is_some() {
                return refused(format!("its {what} are longer than {most} characters"));
            }
        }
        if commands.len() > MAX_COMMANDS {
            return refused(format!("it holds more than {MAX_COMMANDS} commands"));
        }
        if commands.iter().map(String::len).sum::<usize>() > MAX_BYTES {
            return refused(format!("its commands take more than {MAX_BYTES} bytes"));
        }
        let session = agent.session;
        let before = self
            .waiting
            .iter()
            .position(|each| each.agent.session == session);
        if let (Some(at), Some(look)) = (before, &self.look)
            && self.waiting[at].id == look.id
        {
            return refused(
                "the person looks at the one before it: wait for their answer".to_owned(),
            );
        }
        let start = Instant::now();
        let mut draft = world.copy();
        let copied = Instant::now();
        let most = self.most;
        let tried = editor.try_on(&mut draft, &commands, &mut || copied.elapsed() >= most);
        drop(draft);
        self.checked = true;
        self.rests = Some(Instant::now() + start.elapsed() * RESTS);
        let trial = tried?;
        self.made += 1;
        let proposal = Proposal {
            id: self.made,
            agent,
            title,
            words,
            commands,
            effects: effects(&trial, &trial.before),
            before: trial.before,
        };
        match before {
            // At the place of the one before it, so that an agent that proposes again and again
            // does not go behind the others.
            Some(at) => {
                let replaced = std::mem::replace(&mut self.waiting[at], proposal);
                self.end(&replaced, Outcome::Replaced);
            }
            None => self.waiting.push(proposal),
        }
        Ok(self.made)
    }

    /// Keeps `outcome` of `proposal`, which no longer waits.
    fn end(&mut self, proposal: &Proposal, outcome: Outcome) {
        let session = proposal.agent.session;
        self.ended.push_back((proposal.id, session, outcome));
        if self.ended.iter().filter(|each| each.1 == session).count() > OUTCOMES
            && let Some(oldest) = self.ended.iter().position(|each| each.1 == session)
        {
            self.ended.remove(oldest);
        }
    }

    /// Takes the proposal numbered `id` out of those that wait, with the look at it, and keeps
    /// `outcome` of it.
    pub(crate) fn answered(&mut self, id: u64, outcome: Outcome) -> Option<Proposal> {
        let at = self.waiting.iter().position(|each| each.id == id)?;
        let proposal = self.waiting.remove(at);
        self.look.take_if(|look| look.id == id);
        self.end(&proposal, outcome);
        Some(proposal)
    }

    /// What became of the proposal numbered `id`: `Ok(None)` while it waits, and why the level
    /// refuses it now, if the person's look found so; none for a number that no proposal kept has.
    pub(crate) fn state(&self, id: u64) -> Option<Result<Option<&str>, &Outcome>> {
        if self.waiting.iter().any(|each| each.id == id) {
            let refused = self
                .look
                .as_ref()
                .filter(|look| look.id == id)
                .and_then(|look| look.tried.as_ref().err());
            return Some(Ok(refused.map(String::as_str)));
        }
        let ended = self.ended.iter().find(|each| each.0 == id)?;
        Some(Err(&ended.2))
    }

    /// Lets go the proposals and the outcomes of the sessions that `here` no longer holds. Gives
    /// the proposal that the person was looking at, if it is one of them.
    pub(crate) fn sessions(&mut self, here: &dyn Fn(u64) -> bool) -> Option<Proposal> {
        let gone = |each: &Proposal| !here(each.agent.session);
        self.ended.retain(|&(_, session, _)| here(session));
        let looked = self.look.as_ref().map(|look| look.id);
        let looked = self
            .waiting
            .iter()
            .position(|each| gone(each) && Some(each.id) == looked)
            .map(|at| self.waiting.remove(at));
        self.waiting.retain(|each| !gone(each));
        if looked.is_some() {
            self.look = None;
        }
        looked
    }

    /// Another level took the place of the one that they change: none waits any more.
    pub(crate) fn level_opened(&mut self) {
        self.look = None;
        for proposal in std::mem::take(&mut self.waiting) {
            self.end(&proposal, Outcome::Gone("another level was opened"));
        }
    }

    /// Shows `side` of the proposal numbered `id` in the viewports, tried on `world` as it is; ends
    /// the look at another. Gives whether it waits.
    pub(crate) fn show(&mut self, editor: &mut Editor, world: &World, id: u64, side: Side) -> bool {
        if !self.waiting.iter().any(|each| each.id == id) {
            return false;
        }
        match self.look.as_mut().filter(|look| look.id == id) {
            Some(look) => {
                look.side = side;
                self.follow(editor, world);
            }
            None => {
                self.look = None;
                self.look = self.tried(editor, world, id, side);
            }
        }
        if let Some(look) = &mut self.look {
            look.seen |= side == Side::Proposed && look.tried.is_ok();
        }
        true
    }

    /// Tries again the proposal that the person looks at if `world` changed since it was tried, but
    /// during a gesture, which changes it at each frame.
    pub(crate) fn follow(&mut self, editor: &mut Editor, world: &World) {
        let level = (world.number(), world.tick());
        let Some(look) = self.look.as_ref() else {
            return;
        };
        if look.level == level || editor.in_gesture() {
            return;
        }
        let (id, side) = (look.id, look.side);
        let before = self
            .waiting
            .iter()
            .find(|each| each.id == id)
            .map(|each| each.effects.clone());
        let Some(mut next) = self.tried(editor, world, id, side) else {
            self.look = None;
            return;
        };
        let after = self.waiting.iter().find(|each| each.id == id);
        let look = self.look.as_ref().expect("a look, just read");
        let same = after.map(|each| &each.effects) == before.as_ref()
            && look.tried.as_ref().err() == next.tried.as_ref().err();
        if same {
            next.answer = look.answer;
            next.seen = look.seen;
        } else {
            // What changed while the level showed was not seen.
            next.seen = side == Side::Proposed && next.tried.is_ok();
        }
        self.look = Some(next);
    }

    /// The look at `side` of the proposal numbered `id`, tried on a copy of `world`.
    fn tried(&mut self, editor: &mut Editor, world: &World, id: u64, side: Side) -> Option<Look> {
        let proposal = self.waiting.iter_mut().find(|each| each.id == id)?;
        let mut draft = world.copy();
        let tried = match editor.try_on(&mut draft, &proposal.commands, &mut || false) {
            Ok(trial) => {
                draft.update_transforms();
                proposal.effects = effects(&trial, &proposal.before);
                let marked = |roots: &[Entity]| {
                    let mut marked: Vec<Entity> = roots.to_vec();
                    marked.extend(&trial.changed);
                    marked.sort_unstable_by_key(|entity| entity.to_bits());
                    marked.dedup();
                    marked
                };
                Ok(Rc::new(Draft {
                    proposed: marked(&trial.made_roots),
                    now: marked(&trial.deleted_roots),
                    world: draft,
                }))
            }
            Err(error) => Err(error.to_string()),
        };
        self.answers += 1;
        Some(Look {
            id,
            side,
            level: (world.number(), world.tick()),
            tried,
            answer: self.answers,
            seen: false,
        })
    }

    /// The proposal that the person keeps, numbered `id`, as the answer `answer` showed it, `world`
    /// as it is now: its author, its title and its commands.
    ///
    /// # Errors
    ///
    /// [`EditError::Proposal`] when it no longer waits, the viewports did not show what it does
    /// now, or the level refuses it: nothing is kept.
    pub(crate) fn kept(
        &mut self,
        editor: &mut Editor,
        world: &World,
        id: u64,
        answer: u64,
    ) -> Result<(Agent, String, Vec<String>), EditError> {
        self.follow(editor, world);
        let refused = |why: &str| Err(EditError::Proposal(why.to_owned()));
        let Some(look) = self.look.as_ref().filter(|look| look.id == id) else {
            return refused("it is not the one that the view shows");
        };
        if let Err(why) = &look.tried {
            return refused(why);
        }
        if look.answer != answer || !look.seen {
            return refused("what it changes is no longer what you saw: look at it again");
        }
        let proposal = self
            .waiting
            .iter()
            .find(|each| each.id == id)
            .expect("a look is at one that waits");
        Ok((
            proposal.agent.clone(),
            proposal.title.clone(),
            proposal.commands.clone(),
        ))
    }
}

/// What `trial` does to the level, against what its commands found as the proposal was made,
/// `before`.
fn effects(trial: &Trial, before: &[Before]) -> Effects {
    let moved = before.iter().zip(&trial.before).filter_map(|pair| {
        let (what, was, now) = match pair {
            (Before::Deleted { what, count: was }, Before::Deleted { count: now, .. }) => {
                if was == now {
                    return None;
                }
                let entities = |count: usize| match count {
                    1 => "1 entity".to_owned(),
                    count => format!("{count} entities"),
                };
                (what, Some(entities(*was)), Some(entities(*now)))
            }
            (
                Before::Held { what, hash, value },
                Before::Held {
                    hash: hash_now,
                    value: value_now,
                    ..
                },
            ) if hash != hash_now => (what, value.clone(), value_now.clone()),
            _ => return None,
        };
        Some(match (was, now) {
            (Some(was), Some(now)) => format!("{what}: {was} when proposed, {now} now"),
            _ => format!("{what} changed since it was proposed"),
        })
    });
    Effects {
        deleted: trial.deleted.len(),
        changed: trial.changed.len(),
        made: trial.made.len(),
        first: trial.said.clone(),
        more: trial.before.len() - trial.said.len(),
        moved: moved.collect(),
    }
}
