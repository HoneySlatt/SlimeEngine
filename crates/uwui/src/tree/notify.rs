//! Notifications (`docs/adr/0151-rich-widgets.md`): what the program tells the user, stacked by the
//! interface at the window's bottom end, in a layer of its own, each taken away after a time that
//! its kind sets unless the pointer rests on it, read by screen readers as it comes.

use std::time::Duration;

use super::{Element, ElementId, Layer, Place, Role, Ui};
use crate::action::ActionKind;
use crate::host::TargetId;
use crate::style::{Align, FlexDirection};
use crate::time::Instant;

/// How far the stack of notifications stands from the window's bottom and end, in logical pixels.
const MARGIN: f32 = 16.0;

/// How many notifications the stack shows at most: a new one past them takes the oldest's place.
const SHOWN: usize = 5;

/// What a notification tells, which sets how long it stays and how screen readers read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotificationKind {
    /// What went on: 5 seconds, read politely.
    #[default]
    Information,
    /// What went well: 5 seconds, read politely.
    Success,
    /// What may go wrong: 10 seconds, read at once.
    Warning,
    /// What went wrong: until the user closes it, read at once.
    Error,
}

impl NotificationKind {
    /// How long a notification of this kind stays, the pointer resting on it aside; none for one
    /// that stays until it is closed.
    fn time(self) -> Option<Duration> {
        match self {
            Self::Information | Self::Success => Some(Duration::from_secs(5)),
            Self::Warning => Some(Duration::from_secs(10)),
            Self::Error => None,
        }
    }

    /// The class that a style sheet selects a notification of this kind by.
    fn class(self) -> &'static str {
        match self {
            Self::Information => "information",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// What the program tells the user ([`Ui::notify`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notification {
    /// What it tells.
    pub kind: NotificationKind,
    /// Its text.
    pub text: String,
    /// A bar of progress under its text: none for none, `Some(None)` for one that moves without a
    /// share, `Some(Some(share))` for one filled to `share`, from 0 to 1. A notification with a
    /// bar stays until the program takes the bar away or the user closes it.
    pub progress: Option<Option<f32>>,
    /// Its buttons, each its label and the command that a press of it gives the program, as a
    /// shortcut's ([`ActionKind::Command`]), the notification closing.
    pub buttons: Vec<(String, String)>,
}

/// A notification that the interface shows, by the number that [`Ui::notify`] gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NotificationId(u64);

/// The notifications that the interface shows, and their layers.
#[derive(Default)]
pub(super) struct Notices {
    /// Each target's stack, while a notification shows there or its stack waits to be built or
    /// closed.
    stacks: Vec<Stack>,
    /// The notifications, the oldest first.
    shown: Vec<Shown>,
    /// The number that the next notification takes.
    next: u64,
    /// The revision of the last build of a stack.
    revision: u64,
}

/// A notification that shows.
#[derive(Clone, Debug)]
struct Shown {
    id: NotificationId,
    /// What it tells.
    notification: Notification,
    /// When its time started, on the host's clock; none while no target is left to show it, until
    /// the next one's first frame.
    since: Option<Instant>,
    /// The target whose stack shows it.
    target: TargetId,
}

/// The stack of notifications on one target.
struct Stack {
    target: TargetId,
    /// The layer that stacks them, while one shows.
    root: Option<ElementId>,
    /// Whether it is to be built again.
    changed: bool,
    /// The elements of the stack that close a notification or give a command: the close mark's
    /// command is none.
    presses: Vec<(ElementId, NotificationId, Option<String>)>,
}

impl Notices {
    /// `target`'s stack, made if it had none.
    fn stack_mut(&mut self, target: TargetId) -> &mut Stack {
        let at = match self.stacks.iter().position(|stack| stack.target == target) {
            Some(at) => at,
            None => {
                self.stacks.push(Stack {
                    target,
                    root: None,
                    changed: false,
                    presses: Vec::new(),
                });
                self.stacks.len() - 1
            }
        };
        &mut self.stacks[at]
    }
}

impl Ui {
    /// Shows `notification` at the bottom end of the active target's window
    /// ([`Ui::active_target`]), the one that the person used last, over the notifications that show
    /// there, and gives
    /// its number, which [`Ui::update_notification`] and [`Ui::close_notification`] take. It goes
    /// after the time that its kind sets on the host's clock ([`Ui::set_frame_shown`]), counted again
    /// while the pointer rests on it; one with a bar of progress, or an error, stays until it is
    /// closed. Each has a mark that closes it, and its buttons give their commands. One that shows
    /// stays on its window, and moves to the active one if its window's target is removed
    /// ([`Ui::remove_target`]); while every target is removed, it waits for the next, its time
    /// counted from there. Of more than 5, the oldest goes. Screen readers read it as it
    /// comes, a warning or an error at once.
    pub fn notify(&mut self, notification: Notification) -> NotificationId {
        let id = NotificationId(self.notices.next);
        self.notices.next += 1;
        let target = self.interaction.active();
        let since = (!self.interaction.is_removed(target)).then_some(self.now);
        self.notices.shown.push(Shown {
            id,
            notification,
            since,
            target,
        });
        if self.notices.shown.len() > SHOWN {
            let oldest = self.notices.shown.remove(0);
            self.notices_changed(oldest.target);
        }
        self.notices_changed(target);
        id
    }

    /// Notes that the notifications on `target` changed: its stack is built again at its next
    /// frame, which this asks for.
    fn notices_changed(&mut self, target: TargetId) {
        self.notices.stack_mut(target).changed = true;
        // Without a target left, they wait for the next one.
        if !self.interaction.is_removed(target) {
            self.changed_on(target);
        }
    }

    /// The notifications on `target`, removed, move to the active target, its stack forgotten: its
    /// layer went with the target's roots.
    pub(super) fn move_notices(&mut self, target: TargetId) {
        self.notices.stacks.retain(|stack| stack.target != target);
        let to = self.interaction.active();
        let left = !self.interaction.is_removed(to);
        let mut moved = false;
        for shown in &mut self.notices.shown {
            if shown.target == target {
                shown.target = to;
                if !left {
                    shown.since = None;
                }
                moved = true;
            }
        }
        if moved && to != target {
            self.notices_changed(to);
        }
    }

    /// Replaces what the notification `id` tells, as a bar of progress moves on or a task ends, its
    /// time starting again; whether it still shows.
    pub fn update_notification(&mut self, id: NotificationId, notification: Notification) -> bool {
        let now = self.now;
        let Some(shown) = self.notices.shown.iter_mut().find(|shown| shown.id == id) else {
            return false;
        };
        shown.notification = notification;
        shown.since = shown.since.map(|_| now);
        let target = shown.target;
        self.notices_changed(target);
        true
    }

    /// Takes the notification `id` away; whether it showed.
    pub fn close_notification(&mut self, id: NotificationId) -> bool {
        let Some(at) = self.notices.shown.iter().position(|shown| shown.id == id) else {
            return false;
        };
        let closed = self.notices.shown.remove(at);
        self.notices_changed(closed.target);
        true
    }

    /// The notifications that show, the oldest first.
    pub fn notifications(&self) -> Vec<NotificationId> {
        self.notices.shown.iter().map(|shown| shown.id).collect()
    }

    /// How long until the first notification on `t` whose time runs ends, on the host's clock;
    /// none when none waits for its end. The one under the pointer counts its time again at each
    /// frame, so that it ends only once the pointer leaves it, which a frame follows.
    pub(crate) fn notice_remaining(&self, t: TargetId) -> Option<Duration> {
        let rested = self.resting_on(t).and_then(|on| self.notice_of(on));
        self.notices
            .shown
            .iter()
            .filter(|shown| {
                shown.target == t
                    && shown.notification.progress.is_none()
                    && Some(shown.id) != rested
            })
            .filter_map(|shown| {
                let since = self.now - shown.since?;
                Some(shown.notification.kind.time()?.saturating_sub(since))
            })
            .min()
    }

    /// Takes away the notifications on `t` whose time ended, counted again while the pointer rests
    /// on one, builds `t`'s stack again where it changed, and keeps it at the window's bottom end.
    /// Run before `t`'s frame lays out.
    pub(crate) fn settle_notices(&mut self, t: TargetId) {
        let now = self.now;
        // The notification under the pointer starts its time again.
        let rested = self.resting_on(t).and_then(|on| self.notice_of(on));
        let before = self.notices.shown.len();
        self.notices.shown.retain_mut(|shown| {
            if shown.target != t {
                return true;
            }
            if Some(shown.id) == rested {
                shown.since = Some(now);
                return true;
            }
            let since = *shown.since.get_or_insert(now);
            let lasting = shown.notification.progress.is_some();
            match shown.notification.kind.time() {
                Some(time) if !lasting => now - since < time,
                _ => true,
            }
        });
        if self.notices.shown.len() != before {
            self.notices.stack_mut(t).changed = true;
        }
        let Some(at) = self
            .notices
            .stacks
            .iter()
            .position(|stack| stack.target == t)
        else {
            return;
        };
        if std::mem::take(&mut self.notices.stacks[at].changed) {
            self.build_notices(t);
        }
        self.place_notices(t);
    }

    /// Builds `t`'s stack again: a layer at the window's bottom end, each notification a box of
    /// the class `notification` and of its kind's, its text, its bar of progress, its buttons and
    /// the mark that closes it.
    fn build_notices(&mut self, t: TargetId) {
        let shown: Vec<Shown> = self
            .notices
            .shown
            .iter()
            .filter(|shown| shown.target == t)
            .cloned()
            .collect();
        if shown.is_empty() {
            let gone = self.notices.stack_mut(t).root.take();
            self.notices.stacks.retain(|stack| stack.target != t);
            if let Some(root) = gone {
                self.close_layer(root, false);
            }
            return;
        }
        let root = match self.notices.stack_mut(t).root {
            Some(root) => root,
            None => {
                // Without a window's root yet, the stack is built once there is one.
                let Some(over) = self.window_root(t) else {
                    self.notices.stack_mut(t).changed = true;
                    return;
                };
                let layer = Layer {
                    place: Place::At {
                        over,
                        point: [0.0; 2],
                    },
                    modal: false,
                    dismiss: false,
                };
                // It takes the focus from no one.
                let root = self.add_quiet_layer("notifications", layer, |s| s);
                self.notices.stack_mut(t).root = Some(root);
                root
            }
        };
        let mut presses = Vec::new();
        self.notices.revision += 1;
        let revision = self.notices.revision;
        self.build(root, revision, |children| {
            let column =
                Element::container().style(|s| s.direction(FlexDirection::Column).row_gap(8.0));
            children.add("notifications", column, |stack| {
                for Shown {
                    id, notification, ..
                } in &shown
                {
                    let role = match notification.kind {
                        NotificationKind::Warning | NotificationKind::Error => Role::Alert,
                        _ => Role::Status,
                    };
                    let element = Element::container()
                        .style(|s| s.direction(FlexDirection::Column).row_gap(6.0))
                        .class("notification")
                        .class(notification.kind.class())
                        .role(role)
                        .named(notification.text.as_str());
                    stack.add(id.0, element, |card| {
                        let line_box = Element::container()
                            .style(|s| s.column_gap(8.0).align_items(Align::Start));
                        card.add("line", line_box, |line| {
                            let label = Element::label(notification.text.as_str())
                                .style(|s| s.grow(1.0))
                                .role(Role::GenericContainer);
                            line.add("text", label, |_| {});
                            let close = Element::button("×").class("close").named("close");
                            presses.push((line.add("close", close, |_| {}), *id, None));
                        });
                        if let Some(share) = notification.progress {
                            card.add("progress", Element::progress(share), |_| {});
                        }
                        if !notification.buttons.is_empty() {
                            let row_box = Element::container().style(|s| s.column_gap(8.0));
                            card.add("buttons", row_box, |row| {
                                for (place, (label, command)) in
                                    notification.buttons.iter().enumerate()
                                {
                                    let button = Element::button(label.as_str());
                                    let button = row.add(place, button, |_| {});
                                    presses.push((button, *id, Some(command.clone())));
                                }
                            });
                        }
                    });
                }
            });
        });
        self.notices.stack_mut(t).presses = presses;
    }

    /// Keeps `t`'s stack at the window's bottom end, its margin from its edges: a point at that
    /// corner, from which a layer at a point turns up and towards the start.
    fn place_notices(&mut self, t: TargetId) {
        let root = self
            .notices
            .stacks
            .iter()
            .find(|stack| stack.target == t)
            .and_then(|stack| stack.root);
        let (Some(root), Some(over)) = (root, self.window_root(t)) else {
            return;
        };
        let window = self.window_rect(t);
        let rtl = self.root_settings(over).map(|root| root.direction)
            == Some(super::LayoutDirection::RightToLeft);
        let x = if rtl {
            window.x + MARGIN
        } else {
            window.x + window.width - MARGIN
        };
        let place = Place::At {
            over,
            point: [x, window.y + window.height - MARGIN],
        };
        if self.layer_place(root) != Some(place) {
            self.set_layer_place(root, place);
        }
    }

    /// A press of `id`, which the stack of notifications holds: its notification closes, and a
    /// button gives its command. Gives whether `id` is such an element.
    pub(super) fn press_notice(&mut self, id: ElementId) -> bool {
        let Some((_, notification, command)) = self
            .notices
            .stacks
            .iter()
            .flat_map(|stack| &stack.presses)
            .find(|(each, ..)| *each == id)
            .cloned()
        else {
            return false;
        };
        self.close_notification(notification);
        if let Some(command) = command {
            self.queue(None, ActionKind::Command(command));
        }
        true
    }

    /// The notification that holds `id`, if one does.
    fn notice_of(&self, id: ElementId) -> Option<NotificationId> {
        let root = self.root_of(id)?;
        if !self
            .notices
            .stacks
            .iter()
            .any(|stack| stack.root == Some(root))
        {
            return None;
        }
        let mut at = Some(id);
        while let Some(each) = at {
            let node = self.node(each)?;
            if node
                .element
                .classes
                .iter()
                .any(|class| class == "notification")
            {
                return match node.key {
                    super::Key::Index(number) => Some(NotificationId(number)),
                    super::Key::Name(_) => None,
                };
            }
            at = node.parent;
        }
        None
    }

    /// Forgets the stack's layer, which closed: the notifications that still show are built again
    /// in a new one.
    pub(super) fn forget_notices(&mut self, root: ElementId) {
        let notices = &mut self.notices;
        let Some(stack) = notices
            .stacks
            .iter_mut()
            .find(|stack| stack.root == Some(root))
        else {
            return;
        };
        stack.root = None;
        stack.presses.clear();
        let target = stack.target;
        stack.changed = notices.shown.iter().any(|shown| shown.target == target);
    }
}
