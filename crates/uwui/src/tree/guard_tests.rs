//! What a program asks of the person alone, among its own elements ([`Element::guarded`]): no agent
//! answers it, and no press meant for what stood there before does.

use std::time::Duration;

use slime_input::{ButtonState, Key, KeyCode, KeyEvent, MouseButton, NamedKey};
use uwui_agent::Fault;
use uwui_agent::interface::{Action as AgentAction, Request};
use uwui_agent::page::Page;

use super::{Element, ElementId, PERSON_ROOT_DELAY, RootSettings, Ui};
use crate::action::{Action, ActionKind, Intent, Origin};
use crate::host::{Event, Input, Person as _, TargetId, TargetSize};
use crate::style::Dimension;
use crate::text::Fonts;
use crate::time::{EventTime, FrameShown, Instant};

/// When the tests first show the interface: past the clock's zero.
const SHOWN: Instant = Instant::from_nanos(1_000_000_000);

/// The number of the agent's session.
const AGENT: u64 = 7;

/// An interface of a button, `app`, as wide as `beside`, then a box guarded for the answer
/// `answer`, `ask`, of the buttons `refuse` and `keep`; none without an answer.
struct Asked {
    ui: Ui,
    root: ElementId,
    revision: u64,
}

impl Asked {
    fn new() -> Self {
        let mut ui = Ui::new(Fonts::new());
        let size = TargetSize::new([800, 600], 1.0).expect("a size");
        ui.set_target_size(TargetId::MAIN, size);
        let root = ui.add_root("main", RootSettings::on(TargetId::MAIN), |s| s);
        let mut asked = Self {
            ui,
            root,
            revision: 0,
        };
        asked.show(100.0, Some(1));
        asked.at(Duration::ZERO);
        asked
    }

    fn show(&mut self, beside: f32, answer: Option<u64>) {
        let sized = |width: f32| {
            move |s: crate::style::StyleBuilder| {
                s.width(Dimension::Pixels(width))
                    .height(Dimension::Pixels(40.0))
                    .shrink(0.0)
            }
        };
        self.revision += 1;
        self.ui.build(self.root, self.revision, |children| {
            children.add("app", Element::button("app").style(sized(beside)), |_| {});
            if let Some(answer) = answer {
                children.add("ask", Element::container().guarded(answer), |children| {
                    for name in ["refuse", "keep"] {
                        children.add(name, Element::button(name).style(sized(100.0)), |_| {});
                    }
                });
            }
        });
    }

    /// Draws a frame `after` the first.
    fn at(&mut self, after: Duration) {
        self.ui
            .set_frame_shown(TargetId::MAIN, FrameShown::simulated(SHOWN + after));
        self.ui.frame(TargetId::MAIN);
    }

    fn button(&self, name: &str) -> ElementId {
        self.ui
            .element_by_path(&format!("main/{name}"))
            .expect("its button")
    }

    /// The person's click in the middle of the button `name`.
    fn click(&mut self, name: &str) {
        let rect = self.ui.rect(self.button(name)).expect("laid out");
        self.ui
            .pointer_moved(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        self.ui
            .pointer_button(MouseButton::Left, ButtonState::Pressed);
        self.ui
            .pointer_button(MouseButton::Left, ButtonState::Released);
    }

    /// The buttons that the program takes as pressed since the last call.
    fn pressed(&mut self) -> Vec<ElementId> {
        self.ui
            .take_actions()
            .into_iter()
            .filter(|action| action.kind == ActionKind::Press)
            .filter_map(|action| action.element)
            .collect()
    }

    /// Whether a click on *Keep* reaches the program now.
    fn keeps(&mut self) -> bool {
        self.click("ask/keep");
        let keep = self.button("ask/keep");
        self.pressed() == [keep]
    }
}

const BEFORE: Duration = PERSON_ROOT_DELAY
    .checked_sub(Duration::from_millis(1))
    .unwrap();

#[test]
fn the_person_s_click_reaches_the_program_once_half_a_second_passed() {
    let mut asked = Asked::new();
    assert!(!asked.keeps(), "as it first shows");
    asked.at(BEFORE);
    assert!(!asked.keeps(), "just before");
    asked.at(PERSON_ROOT_DELAY);
    assert!(asked.keeps());
    assert!(
        asked.ui.take_person_actions().is_empty(),
        "its actions are the program's, not the host's"
    );
    // What is beside it waits for nothing.
    let mut asked = Asked::new();
    asked.click("app");
    assert_eq!(asked.pressed(), [asked.button("app")]);
}

/// A press begun before and let go after acts at no release.
#[test]
fn a_press_begun_too_early_answers_nothing_when_let_go() {
    let mut asked = Asked::new();
    let rect = asked.ui.rect(asked.button("ask/keep")).expect("laid out");
    asked.ui.pointer_moved(rect.x + 1.0, rect.y + 1.0);
    asked
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    asked.at(PERSON_ROOT_DELAY * 2);
    asked
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Released);
    assert_eq!(asked.pressed(), []);
}

#[test]
fn it_waits_again_once_it_asks_another_answer_moves_or_shows_again() {
    let mut asked = Asked::new();
    let mut now = PERSON_ROOT_DELAY;
    asked.at(now);
    assert!(asked.keeps());
    for (what, change) in [
        ("another answer", (100.0, Some(2))),
        ("moved", (150.0, Some(2))),
    ] {
        asked.show(change.0, change.1);
        asked.at(now);
        assert!(!asked.keeps(), "{what}");
        now += PERSON_ROOT_DELAY;
        asked.at(now);
        assert!(asked.keeps(), "{what}, half a second after");
    }
    // Built again as it was, it goes on.
    asked.show(150.0, Some(2));
    asked.at(now);
    assert!(asked.keeps(), "unchanged");
    asked.show(150.0, None);
    asked.at(now);
    asked.show(150.0, Some(2));
    asked.at(now);
    assert!(!asked.keeps(), "gone and back");
}

/// Between a change of what it asks and the frame that shows it, no press counts for either.
#[test]
fn a_press_before_the_frame_that_shows_the_change_answers_nothing() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY);
    asked.show(100.0, Some(2));
    assert!(!asked.keeps());
}

/// The click that brings the window forward answers nothing.
#[test]
fn it_waits_once_its_window_takes_the_focus() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY * 4);
    let focused = Event::new(
        TargetId::MAIN,
        EventTime::simulated(SHOWN + PERSON_ROOT_DELAY * 4),
        Input::Focus(true),
    );
    let _ = asked.ui.event(focused);
    assert!(!asked.keeps());
    asked.at(PERSON_ROOT_DELAY * 5);
    assert!(asked.keeps());
}

/// No agent presses it, gives it the focus, moves the focus into it, nor accepts what the person's
/// focus holds there; it still reads it.
#[test]
fn no_agent_answers_it() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY);
    let keep = asked.button("ask/keep");
    let agent = Origin::Agent(AGENT);
    asked.ui.act(Action {
        element: Some(keep),
        kind: ActionKind::Press,
        origin: agent,
    });
    assert_eq!(asked.pressed(), []);
    // Tab goes round the button beside alone.
    for _ in 0..4 {
        asked.ui.act(Action {
            element: None,
            kind: ActionKind::Intent(Intent::Next),
            origin: agent,
        });
        assert_eq!(asked.ui.focus(), Some(asked.button("app")));
    }
    let ask = |ui: &mut Ui, element: &str, action: AgentAction| {
        let element = element.to_owned();
        let request = Request::Act { element, action };
        crate::agents::answer(ui, &request, AGENT, Page::new(100, 1 << 20), || false)
            .expect_err("refused")
    };
    for action in [AgentAction::Press, AgentAction::Focus] {
        let fault = ask(&mut asked.ui, "main/ask/keep", action);
        assert_eq!(fault.code, Fault::REFUSED);
        assert!(fault.message.contains("the person alone"), "{fault:?}");
    }
    // The person's focus there is the person's: an agent neither accepts it nor takes it away.
    asked.ui.set_focus(Some(keep));
    for action in [AgentAction::Accept, AgentAction::Next] {
        let fault = ask(&mut asked.ui, "", action);
        assert!(fault.message.contains("the person's alone"), "{fault:?}");
    }
    assert_eq!(asked.ui.focus(), Some(keep));
    assert_eq!(asked.pressed(), []);
    let elements = Request::Elements {
        role: "button".to_owned(),
        name: "keep".to_owned(),
        cursor: None,
        limit: None,
        bytes: None,
    };
    let read = crate::agents::answer(
        &mut asked.ui,
        &elements,
        AGENT,
        Page::new(100, 1 << 20),
        || false,
    );
    assert!(format!("{read:?}").contains("main/ask/keep"), "{read:?}");
}

/// The person answers it by the keys too.
#[test]
fn the_person_s_keys_answer_it() {
    let mut asked = Asked::new();
    let keep = asked.button("ask/keep");
    let accept = Action {
        element: None,
        kind: ActionKind::Intent(Intent::Accept),
        origin: Origin::Person,
    };
    asked.ui.set_focus(Some(keep));
    asked.ui.act(accept.clone());
    assert_eq!(asked.pressed(), [], "a key already on its way");
    asked.at(PERSON_ROOT_DELAY);
    asked.ui.act(accept);
    assert_eq!(asked.pressed(), [keep]);
}

/// The buttons pressed by a click where the pointer is.
fn clicked(asked: &mut Asked) -> Vec<ElementId> {
    for state in [ButtonState::Pressed, ButtonState::Released] {
        asked.ui.pointer_button(MouseButton::Left, state);
    }
    asked.pressed()
}

/// The Enter key, `state`, a repeat of the one held if `repeat`.
fn enter(asked: &mut Asked, state: ButtonState, repeat: bool) {
    asked.ui.key(&KeyEvent {
        physical: KeyCode::Unidentified,
        logical: Key::Named(NamedKey::Enter),
        text: None,
        state,
        repeat,
    });
}

/// A press begun for one answer, let go long after the bar asked for another.
#[test]
fn a_press_begun_for_another_answer_answers_nothing() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY);
    let rect = asked.ui.rect(asked.button("ask/keep")).expect("laid out");
    asked.ui.pointer_moved(rect.x + 1.0, rect.y + 1.0);
    asked
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    // What a press answers changed under the button held.
    asked.show(100.0, Some(2));
    asked.at(PERSON_ROOT_DELAY + Duration::from_millis(16));
    asked.at(PERSON_ROOT_DELAY * 3);
    asked
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Released);
    assert_eq!(
        asked.pressed(),
        [],
        "pressed for the answer 1, let go on the answer 2"
    );
}

/// A press begun before the element moved under the pointer held.
#[test]
fn a_press_begun_before_it_showed_there() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY);
    let rect = asked.ui.rect(asked.button("ask/keep")).expect("laid out");
    asked.ui.pointer_moved(rect.x + 60.0, rect.y + 1.0);
    asked
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    // It moved by half a button, the pointer still over it.
    asked.show(130.0, Some(1));
    asked.at(PERSON_ROOT_DELAY + Duration::from_millis(16));
    asked.at(PERSON_ROOT_DELAY * 3);
    asked
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Released);
    assert_eq!(asked.pressed(), [], "pressed before it moved");
}

/// A key pressed in the half second, and held: its repeats answer nothing.
#[test]
fn a_key_held_from_the_half_second_answers_nothing() {
    let mut asked = Asked::new();
    let keep = asked.button("ask/keep");
    asked.ui.set_focus(Some(keep));
    asked.at(Duration::from_millis(100));
    enter(&mut asked, ButtonState::Pressed, false);
    assert_eq!(asked.pressed(), [], "in the half second");
    for at in (130..800).step_by(30) {
        asked.at(Duration::from_millis(at));
        enter(&mut asked, ButtonState::Pressed, true);
        assert_eq!(
            asked.pressed(),
            [],
            "the key still held, {at} ms after it showed"
        );
    }
}

/// A key held presses a button once.
#[test]
fn a_key_held_presses_once() {
    let mut asked = Asked::new();
    let keep = asked.button("ask/keep");
    asked.ui.set_focus(Some(keep));
    asked.at(PERSON_ROOT_DELAY);
    enter(&mut asked, ButtonState::Pressed, false);
    assert_eq!(asked.pressed(), [keep]);
    // The answer changes as the key is held.
    asked.show(100.0, Some(2));
    asked.at(PERSON_ROOT_DELAY);
    for at in (530..1300).step_by(30) {
        asked.at(Duration::from_millis(at));
        enter(&mut asked, ButtonState::Pressed, true);
        assert_eq!(asked.pressed(), [], "the key still held, at {at} ms");
    }
}

/// What lay over it goes: the second click of a double click meant for that answers nothing.
#[test]
fn it_waits_once_what_covered_it_goes() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY * 4);
    let keep = asked.ui.rect(asked.button("ask/keep")).expect("laid out");
    let over = asked.ui.add_root(
        "dialog",
        RootSettings {
            modal: true,
            ..RootSettings::on(TargetId::MAIN)
        },
        |s| s,
    );
    asked.ui.build(over, 1, |children| {
        children.add(
            "ok",
            Element::button("ok").style(|s| {
                s.width(Dimension::Pixels(800.0))
                    .height(Dimension::Pixels(600.0))
            }),
            |_| {},
        );
    });
    asked.at(PERSON_ROOT_DELAY * 4);
    let ok = asked.ui.children(over)[0];
    asked.ui.pointer_moved(keep.x + 5.0, keep.y + 5.0);
    assert_eq!(clicked(&mut asked), [ok]);
    asked.ui.remove(over);
    asked.at(PERSON_ROOT_DELAY * 4 + Duration::from_millis(16));
    assert_eq!(
        clicked(&mut asked),
        [],
        "the second click of a double click"
    );
    // Nor does the key that closed it, pressed again.
    asked.ui.set_focus(Some(asked.button("ask/keep")));
    asked.at(PERSON_ROOT_DELAY * 4 + Duration::from_millis(100));
    enter(&mut asked, ButtonState::Pressed, false);
    assert_eq!(asked.pressed(), []);
}

/// A menu that covers it closes at the click that chooses: the second click of a double click
/// answers nothing, though no modal root stood over it.
#[test]
fn it_waits_after_a_press_on_what_covers_it() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY * 4);
    let keep = asked.ui.rect(asked.button("ask/keep")).expect("laid out");
    let over = asked
        .ui
        .add_root("menu", RootSettings::on(TargetId::MAIN), |s| s);
    asked.ui.build(over, 1, |children| {
        let all = |s: crate::style::StyleBuilder| {
            s.width(Dimension::Pixels(800.0))
                .height(Dimension::Pixels(600.0))
        };
        children.add("choose", Element::button("choose").style(all), |_| {});
    });
    asked.at(PERSON_ROOT_DELAY * 4);
    let choose = asked.ui.children(over)[0];
    asked.ui.pointer_moved(keep.x + 5.0, keep.y + 5.0);
    assert_eq!(clicked(&mut asked), [choose]);
    asked.ui.remove(over);
    asked.at(PERSON_ROOT_DELAY * 4 + Duration::from_millis(16));
    assert_eq!(clicked(&mut asked), []);
    asked.at(PERSON_ROOT_DELAY * 6);
    assert_eq!(clicked(&mut asked), [asked.button("ask/keep")]);
}

/// A button as large as the window, on a root of its own that is not modal.
fn covered_by(asked: &mut Asked, key: &'static str) -> ElementId {
    let over = asked
        .ui
        .add_root(key, RootSettings::on(TargetId::MAIN), |s| s);
    asked.ui.build(over, 1, |children| {
        let all = |s: crate::style::StyleBuilder| {
            s.width(Dimension::Pixels(800.0))
                .height(Dimension::Pixels(600.0))
        };
        children.add("over", Element::button("over").style(all), |_| {});
    });
    over
}

/// What covers it goes by itself, without a press: the click meant for that lands on it.
#[test]
fn it_waits_once_what_is_not_modal_goes_by_itself() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY * 4);
    let keep = asked.ui.rect(asked.button("ask/keep")).expect("laid out");
    let over = covered_by(&mut asked, "notice");
    asked.at(PERSON_ROOT_DELAY * 8);
    asked.ui.pointer_moved(keep.x + 5.0, keep.y + 5.0);
    // It goes, its time ended, as the person presses it.
    asked.ui.remove(over);
    asked.at(PERSON_ROOT_DELAY * 8 + Duration::from_millis(4));
    assert_eq!(
        clicked(&mut asked),
        [],
        "4 ms after what covered it went, a click meant for that"
    );
}

/// The palette, opened from the keyboard with the focus on *Keep*, gives the focus back to it as
/// Enter chooses; the second Enter of a double press.
#[test]
fn it_waits_once_the_focus_comes_back_to_it() {
    let mut asked = Asked::new();
    let keep = asked.button("ask/keep");
    asked.at(PERSON_ROOT_DELAY * 4);
    asked.ui.set_focus(Some(keep));
    asked.ui.open_palette(
        "Find an operation",
        vec![super::PaletteCommand {
            command: "file.save".to_owned(),
            name: "Save the level".to_owned(),
        }],
    );
    asked.at(PERSON_ROOT_DELAY * 8);
    assert!(asked.ui.palette_open());
    enter(&mut asked, ButtonState::Pressed, false);
    enter(&mut asked, ButtonState::Released, false);
    let first = asked.ui.take_actions();
    assert!(!asked.ui.palette_open(), "{first:?}");
    asked.at(PERSON_ROOT_DELAY * 8 + Duration::from_millis(16));
    assert_eq!(asked.ui.focus(), Some(keep), "the focus came back");
    enter(&mut asked, ButtonState::Pressed, false);
    assert_eq!(asked.pressed(), [], "a second Enter, 16 ms later");
}

/// Another answer alone asks for the frame that starts its half second.
#[test]
fn another_answer_alone_asks_for_a_frame() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY);
    assert!(!asked.ui.needs_frame(TargetId::MAIN));
    asked.show(100.0, Some(2));
    assert!(
        asked.ui.needs_frame(TargetId::MAIN),
        "a host that draws on demand never lets it take a press again"
    );
}

/// A press let go as it moved shows no more, or asks for the frame that shows it.
#[test]
fn a_press_let_go_shows_no_more() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY);
    let keep = asked.button("ask/keep");
    let rect = asked.ui.rect(keep).expect("laid out");
    asked.ui.pointer_moved(rect.x + 60.0, rect.y + 1.0);
    asked
        .ui
        .pointer_button(MouseButton::Left, ButtonState::Pressed);
    asked.at(PERSON_ROOT_DELAY + Duration::from_millis(8));
    asked.show(130.0, Some(1));
    asked.at(PERSON_ROOT_DELAY + Duration::from_millis(16));
    let pressed = asked.ui.state(keep).expect("there").pressed;
    let marked = asked.ui.node(keep).expect("there").changed;
    assert!(!pressed);
    assert!(
        asked.ui.needs_frame(TargetId::MAIN) || !(marked.paint || marked.style),
        "drawn as pressed until something else changes: {marked:?}"
    );
}

/// A click beside a menu that closes it, on the button.
#[test]
fn a_click_that_closes_a_menu_answers_nothing() {
    let mut asked = Asked::new();
    asked.at(PERSON_ROOT_DELAY * 4);
    let app = asked.button("app");
    let menu = asked.ui.open_layer(
        "menu",
        super::Layer {
            place: super::Place::Beside {
                element: app,
                side: super::Side::Below,
                along: super::Along::Start,
            },
            modal: false,
            dismiss: true,
        },
        |s| s,
    );
    asked.ui.build(menu, 1, |children| {
        children.add("choose", Element::button("choose"), |_| {});
    });
    asked.at(PERSON_ROOT_DELAY * 8);
    asked.click("ask/keep");
    let keep = asked.button("ask/keep");
    assert!(
        asked.ui.element(menu).is_none(),
        "the click closed the menu"
    );
    let pressed = asked.pressed();
    assert!(!pressed.contains(&keep), "and it pressed Keep");
}
