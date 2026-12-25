//! The bar at the foot of the viewports through which the person answers what an agent proposes
//! (`docs/adr/0377-an-agent-proposes-a-step-shown-on-a-copy-of-the-world-kept-whole-by-the-person-alone.md`):
//! who proposes, what the editor counts of it, then what the agent says of it, and, once the person
//! looks at it, what its first commands do; *Refuse* and *Show
//! in the view*, which the two sides to look at take the place of; and *Keep*, once the view showed
//! what it does. No agent acts on it, and it takes no click in the half second after what it asks
//! changed ([`Element::guarded`]).

use slime_render::glam::DVec3;
use slime_world::{Entity, World};
use uwui::action::{Action, ActionKind, FieldValue};
use uwui::style::{Dimension, FlexDirection};
use uwui::tree::{Element, ElementId, Ui};

use crate::pane::Pane;
use crate::proposal::{Draft, Side};
use crate::shared::{Request, ShownProposal};

/// The bar's largest width, in logical pixels: a line of text that reads at a glance.
const WIDTH: f32 = 640.0;

/// How many of the values that moved since the proposal was made the bar names, the others
/// counted.
const MOVED: usize = 3;

/// The bar, as the window last built it.
#[derive(Debug, Default)]
pub(crate) struct ProposalBar {
    /// What it shows, with how many of the entities that the proposal touches no view shows; and a
    /// count of its changes, which it is built for.
    shown: Option<(ShownProposal, usize)>,
    built: u64,
    /// The buttons, each with what it answers; and the two sides to look at, with the proposal's
    /// number.
    buttons: Vec<(ElementId, Answer)>,
    sides: Option<(ElementId, u64)>,
}

/// What a button of the bar answers of the proposal of this number.
#[derive(Clone, Copy, Debug)]
enum Answer {
    Refuse(u64),
    Show(u64),
    /// Keeps it as the look of the second number showed it.
    Keep(u64, u64),
}

impl ProposalBar {
    /// Builds it into `slot`, empty without a proposal, `unseen` entities of it in no view.
    pub(crate) fn build(
        &mut self,
        ui: &mut Ui,
        slot: ElementId,
        proposal: Option<&ShownProposal>,
        unseen: usize,
    ) {
        let same = match (&self.shown, proposal) {
            (Some((shown, before)), Some(proposal)) => shown == proposal && *before == unseen,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.shown = proposal.map(|proposal| (proposal.clone(), unseen));
            self.built += 1;
        }
        let (shown, buttons, sides) = (&self.shown, &mut self.buttons, &mut self.sides);
        ui.build(slot, self.built, |slot| {
            buttons.clear();
            *sides = None;
            let Some((proposal, unseen)) = shown else {
                return;
            };
            let bar = Element::container()
                .style(|s| {
                    s.direction(FlexDirection::Column)
                        .padding(10.0)
                        .row_gap(6.0)
                        .max_width(Dimension::Pixels(WIDTH))
                })
                .class("panel")
                .named("proposal")
                // The number of a look, from 1; none is open for 0.
                .guarded(proposal.look.as_ref().map_or(0, |look| look.answer));
            // Another proposal is another bar, which takes no click meant for the one before.
            slot.add(format!("proposal {}", proposal.id), bar, |bar| {
                for (place, line) in lines(proposal, *unseen).into_iter().enumerate() {
                    let label =
                        Element::label(line.text).style(|s| s.min_width(Dimension::Pixels(0.0)));
                    let label = if line.said_by_agent {
                        label.class("muted")
                    } else {
                        label
                    };
                    bar.add(format!("line {place}"), label, |_| {});
                }
                // The last row, at the foot of the view: the text above it grows upward, and no
                // button moves. Each has its own place, whichever show.
                let row = Element::container().style(|s| s.column_gap(8.0));
                bar.add("answers", row, |row| {
                    let id = proposal.id;
                    let refuse = row.add("refuse", Element::button("Refuse"), |_| {});
                    buttons.push((refuse, Answer::Refuse(id)));
                    let Some(look) = &proposal.look else {
                        let show = row.add("show", Element::button("Show in the view"), |_| {});
                        buttons.push((show, Answer::Show(id)));
                        return;
                    };
                    if look.refused.is_some() {
                        return;
                    }
                    let chosen = usize::from(look.side == Side::Proposed);
                    let segments = Element::segments(chosen).named("what the view shows");
                    let segments = row.add("sides", segments, |segments| {
                        segments.add("now", Element::segment("Now"), |_| {});
                        segments.add("proposed", Element::segment("Proposed"), |_| {});
                    });
                    *sides = Some((segments, id));
                    if look.seen {
                        let keep = Element::button("Keep");
                        let keep = row.add("keep", keep, |_| {});
                        buttons.push((keep, Answer::Keep(id, look.answer)));
                    }
                });
            });
        });
    }

    /// What `action` asks, if it is on one of the bar's elements.
    pub(crate) fn request(&self, action: &Action) -> Option<Request> {
        match (&action.kind, action.element) {
            (ActionKind::Press, Some(id)) => self
                .buttons
                .iter()
                .find(|(button, _)| *button == id)
                .map(|&(_, answer)| match answer {
                    Answer::Refuse(proposal) => Request::Refuse(proposal),
                    Answer::Show(proposal) => Request::Look {
                        proposal,
                        side: Side::Proposed,
                    },
                    Answer::Keep(proposal, answer) => Request::Keep { proposal, answer },
                }),
            (ActionKind::Committed(FieldValue::Chosen(place)), Some(id)) => self
                .sides
                .filter(|&(sides, _)| sides == id)
                .map(|(_, proposal)| Request::Look {
                    proposal,
                    side: if *place == 0 {
                        Side::Now
                    } else {
                        Side::Proposed
                    },
                }),
            _ => None,
        }
    }
}

/// A line of the bar's text.
struct Line {
    text: String,
    /// Whether it is the agent's words, which show apart from the editor's own.
    said_by_agent: bool,
}

/// What the bar says of `proposal`, `unseen` entities of it in no view: the editor's own words
/// first, the agent's after them.
fn lines(proposal: &ShownProposal, unseen: usize) -> Vec<Line> {
    let editor = |text: String| Line {
        text,
        said_by_agent: false,
    };
    let agent = |text: String| Line {
        text,
        said_by_agent: true,
    };
    let mut lines = vec![editor(format!(
        "{} proposes: {}",
        proposal.by, proposal.effects
    ))];
    if let Some(look) = &proposal.look {
        if let Some(why) = &look.refused {
            lines.push(editor(format!("It can no longer be applied: {why}")));
        } else {
            lines.extend(proposal.first.iter().cloned().map(editor));
            match proposal.more {
                0 => {}
                1 => lines.push(editor("and 1 more change".to_owned())),
                count => lines.push(editor(format!("and {count} more changes"))),
            }
            match unseen {
                0 => {}
                1 => lines.push(editor("1 of these entities is out of view".to_owned())),
                count => lines.push(editor(format!("{count} of these entities are out of view"))),
            }
            lines.extend(proposal.moved.iter().take(MOVED).cloned().map(editor));
            match proposal.moved.len().saturating_sub(MOVED) {
                0 => {}
                count => lines.push(editor(format!(
                    "{count} others changed since it was proposed"
                ))),
            }
        }
    }
    if !proposal.title.is_empty() {
        lines.push(agent(format!("“{}”", proposal.title)));
    }
    if proposal.look.is_some() && !proposal.words.is_empty() {
        lines.push(agent(format!("“{}”", proposal.words)));
    }
    match proposal.after {
        0 => {}
        1 => lines.push(editor("1 other proposal waits after it".to_owned())),
        count => lines.push(editor(format!("{count} other proposals wait after it"))),
    }
    lines
}

/// How many of the entities that `draft` changes, makes or deletes of `world` no view shows: each
/// of `views`, a pane with its image's width over its height, has where the entity stands outside
/// of its image; or it is one of those that the user hid, as `hidden` says, or stands nowhere.
pub(crate) fn unseen(
    world: &World,
    draft: &Draft,
    views: &[(&Pane, f32)],
    hidden: &dyn Fn(Entity) -> bool,
) -> usize {
    let matrices: Vec<_> = views
        .iter()
        .map(|(pane, aspect)| pane.navigation.camera().view_projection(*aspect))
        .collect();
    let seen = |world: &World, entity: Entity| {
        let Some(at) = world.interpolated_transform(entity, 1.0) else {
            return false;
        };
        let at: DVec3 = at.translation;
        !hidden(entity)
            && matrices.iter().any(|matrix| {
                let clip = *matrix * at.extend(1.0);
                clip.w > 0.0 && clip.x.abs() <= clip.w && clip.y.abs() <= clip.w
            })
    };
    let proposed = draft.proposed.iter();
    let after = proposed.filter(|&&entity| !seen(&draft.world, entity));
    // What it deletes stands in the level alone.
    let deleted = draft.now.iter().filter(|&&entity| {
        !draft.world.contains(entity) && world.contains(entity) && !seen(world, entity)
    });
    after.count() + deleted.count()
}
