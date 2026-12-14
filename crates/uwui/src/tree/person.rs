//! The person's roots and the origin of actions
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
//!
//! A root of the person's alone ([`RootSettings::person`]), the prompt that asks the person whether
//! an agent may drive the program, or the mark that names the agents attached, stands above the
//! program's roots on its target. No agent reaches it: no action of an agent's acts on it or
//! moves the focus into it, and `uwui::agents` neither lists it, nor finds it at a pixel, nor waits
//! on it, nor captures it, nor reads its style. A press reaches none of its elements in its first
//! half second, so that a click or a key meant for what stood there before it answers nothing.

use std::time::Duration;

use super::{ElementId, RootSettings, Ui};
use crate::action::{Action, ActionKind, Origin};
use crate::host::TargetId;
use crate::time::Instant;

/// How long a person's root takes no action once added: longer than a click or a key already on
/// its way, short enough not to keep the person waiting.
pub const PERSON_ROOT_DELAY: Duration = Duration::from_millis(500);

/// The person's roots that stand, each with the time from which its elements take actions.
#[derive(Debug, Default)]
pub(super) struct PersonRoots {
    roots: Vec<(ElementId, Instant)>,
}

impl Ui {
    /// Adds a root of the person's alone of `element` on `target`, modal or not, named `key` in
    /// paths, as [`Ui::add_root`] says: the host's prompt, or its mark
    /// (`uwui::agents::consent`).
    #[cfg(feature = "agents")]
    pub(crate) fn add_person_root(
        &mut self,
        key: &str,
        modal: bool,
        target: TargetId,
        element: super::Element,
    ) -> ElementId {
        let settings = RootSettings {
            modal,
            person: true,
            ..RootSettings::on(target)
        };
        self.add_root_element(super::Key::from(key), settings, element)
    }

    /// Queues the action `kind` on `element`, done by the origin of what the interface does now
    /// ([`Action::origin`]): left out for an element of a person's root that an agent reaches, or
    /// that takes no action yet ([`PERSON_ROOT_DELAY`]).
    pub(super) fn queue(&mut self, element: Option<ElementId>, kind: ActionKind) {
        let origin = self.interaction.origin;
        if element.is_some_and(|id| !self.takes_action(id, origin)) {
            return;
        }
        self.interaction.actions.push(Action {
            element,
            kind,
            origin,
        });
    }

    /// Does `act` as `origin` did it: every action that it queues carries that origin.
    pub(crate) fn as_origin<R>(&mut self, origin: Origin, act: impl FnOnce(&mut Self) -> R) -> R {
        let before = std::mem::replace(&mut self.interaction.origin, origin);
        let done = act(self);
        self.interaction.origin = before;
        done
    }

    /// Whether an action of `origin` reaches `id`: any element that is not the person's alone; an
    /// element of a person's root, for the person, once its first half second has passed.
    pub(super) fn takes_action(&self, id: ElementId, origin: Origin) -> bool {
        let Some(&(_, from)) = self.person_root_of(id) else {
            return true;
        };
        !origin.is_agent() && self.now >= from
    }

    /// Whether an agent may give `id` the focus: any element but those of a person's root.
    pub(super) fn agent_reaches(&self, id: ElementId) -> bool {
        !self.interaction.origin.is_agent() || !self.is_persons(id)
    }

    /// Whether `id` lies in a root of the person's alone ([`RootSettings::person`]), which no
    /// agent reaches.
    pub fn is_persons(&self, id: ElementId) -> bool {
        self.person_root_of(id).is_some()
    }

    /// The person's root that `id` lies in, and the time from which it takes actions.
    fn person_root_of(&self, id: ElementId) -> Option<&(ElementId, Instant)> {
        // Most interfaces hold no person's root: no walk to the root then.
        if self.persons.roots.is_empty() {
            return None;
        }
        let root = self.root_of(id)?;
        self.persons.roots.iter().find(|(each, _)| *each == root)
    }

    /// Whether a person's modal root stands on `target`, a prompt: while it does, an agent's act
    /// on that target is refused, and its host takes none of an agent's input there, keys and
    /// pointer included.
    pub fn asks_person(&self, target: TargetId) -> bool {
        self.persons.roots.iter().any(|&(root, _)| {
            self.node(root)
                .and_then(|node| node.root)
                .is_some_and(|settings| settings.modal && settings.target == target)
        })
    }

    /// `root`, just added with `settings`, joins the person's roots if it is one; then the person's
    /// roots stand above every other.
    pub(super) fn person_root_added(&mut self, root: ElementId, settings: RootSettings) {
        if settings.person {
            self.persons
                .roots
                .push((root, self.now + PERSON_ROOT_DELAY));
        }
        self.keep_person_roots_on_top();
    }

    /// `root` went: it is no longer the person's.
    pub(super) fn person_root_removed(&mut self, root: ElementId) {
        self.persons.roots.retain(|&(each, _)| each != root);
    }

    /// Places the person's roots above the program's, in their order, as a root is added or
    /// raised: the program's roots and layers stand below them.
    pub(super) fn keep_person_roots_on_top(&mut self) {
        if self.persons.roots.is_empty() {
            return;
        }
        let persons = &self.persons.roots;
        let first_below = self
            .roots
            .iter()
            .rposition(|root| !persons.iter().any(|&(each, _)| each == *root));
        let first_person = self
            .roots
            .iter()
            .position(|root| persons.iter().any(|&(each, _)| each == *root));
        if first_below.is_none_or(|below| first_person.is_none_or(|person| below < person)) {
            return;
        }
        let (mut theirs, program): (Vec<ElementId>, Vec<ElementId>) = self
            .roots
            .iter()
            .partition(|root| persons.iter().any(|&(each, _)| each == **root));
        let mut roots = program;
        roots.append(&mut theirs);
        let before = std::mem::replace(&mut self.roots, roots);
        // The roots that moved take other numbers, which their elements' paths begin with, and
        // their targets draw them in another order.
        let moved: Vec<ElementId> = self
            .roots
            .iter()
            .zip(&before)
            .filter(|(now, was)| now != was)
            .map(|(&now, _)| now)
            .collect();
        for root in moved {
            let target = self.root_target(root);
            self.changed_on(target);
            self.top_changed_on(target);
            self.mark_place_below(root);
        }
    }
}
