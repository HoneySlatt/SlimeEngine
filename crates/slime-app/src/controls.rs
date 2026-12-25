//! Which keys and mouse buttons give a game's actions their values: a table in the game's code,
//! which the run follows
//! (`docs/adr/0364-the-world-changes-in-its-steps-and-by-commands-between-two-of-them.md`).

use std::time::Duration;

use slime_platform::{ButtonState, Event, KeyCode, MouseButton};
use slime_sim::{Action, InputQueue};

/// A key, by its position on the keyboard, or a button of the mouse, that a game's [`Controls`]
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// A key: on a French layout, `KeyCode::KeyW` is the key that writes Z.
    Key(KeyCode),
    /// A button of the mouse.
    Mouse(MouseButton),
}

impl From<KeyCode> for Button {
    fn from(key: KeyCode) -> Self {
        Self::Key(key)
    }
}

impl From<MouseButton> for Button {
    fn from(button: MouseButton) -> Self {
        Self::Mouse(button)
    }
}

/// Which keys and mouse buttons give a game's actions their values, which its rules read
/// ([`Input`](slime_sim::Input)): a run follows it from the window's events, and from the keys that
/// a tool presses through the development channel, with a window or without
/// ([`AppConfig::controls`](crate::AppConfig::controls)).
///
/// Several keys may give one action: a button is held while any of its keys is. An event that the
/// presentation or its interface took gives nothing, but a key let go, so that none stays held.
///
/// ```
/// use slime_app::{Action, Controls};
/// use slime_platform::{KeyCode, MouseButton};
///
/// const REST: Action = Action::new("rest");
/// const FORWARD: Action = Action::new("forward");
/// const LOOK: Action = Action::new("look");
///
/// let controls = Controls::new()
///     .button(REST, KeyCode::KeyE)
///     .button(REST, MouseButton::Right)
///     .axis(FORWARD, KeyCode::KeyW, KeyCode::KeyS)
///     .turn(LOOK, KeyCode::ArrowLeft, KeyCode::ArrowRight, 1.8);
/// # let _ = controls;
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Controls {
    /// Each button with its action and what it adds to it while it is held.
    bound: Vec<(Button, Action, f32)>,
    /// The actions that turn while their buttons are held, each with its speed.
    turns: Vec<(Action, f32)>,
}

impl Controls {
    /// No key gives anything.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `action` is 1 while `button` is held, and 0 otherwise.
    #[must_use]
    pub fn button(mut self, action: Action, button: impl Into<Button>) -> Self {
        self.bound.push((button.into(), action, 1.0));
        self
    }

    /// `action` is 1 while `positive` is held, −1 while `negative` is, and 0 while neither or both
    /// are.
    #[must_use]
    pub fn axis(
        mut self,
        action: Action,
        positive: impl Into<Button>,
        negative: impl Into<Button>,
    ) -> Self {
        self.bound.push((positive.into(), action, 1.0));
        self.bound.push((negative.into(), action, -1.0));
        self
    }

    /// `action`, an angle, grows by `speed` a second of real time while `positive` is held, and
    /// falls by as much while `negative` is; it stands while neither or both are. It turns while
    /// game time is paused too. An action turns at one speed, the last that it was given.
    #[must_use]
    pub fn turn(
        mut self,
        action: Action,
        positive: impl Into<Button>,
        negative: impl Into<Button>,
        speed: f32,
    ) -> Self {
        self.turns.retain(|(turned, _)| *turned != action);
        self.turns.push((action, speed));
        self.axis(action, positive, negative)
    }

    /// What `action` is worth while `held` are: its value, or the rate at which it turns.
    fn value(&self, action: Action, held: &[Button]) -> f32 {
        let sum: f32 = self
            .bound
            .iter()
            .filter(|(button, bound, _)| *bound == action && held.contains(button))
            .map(|(.., weight)| weight)
            .sum();
        sum.clamp(-1.0, 1.0) * self.speed(action).unwrap_or(1.0)
    }

    /// The speed at which `action` turns, if it does.
    fn speed(&self, action: Action) -> Option<f32> {
        let turn = self.turns.iter().find(|(turned, _)| *turned == action);
        turn.map(|(_, speed)| *speed)
    }
}

/// The keys and the buttons held in a run, and what its game's table makes of them.
#[derive(Debug, Default)]
pub(crate) struct Hands {
    controls: Controls,
    held: Vec<Button>,
}

impl Hands {
    pub(crate) fn new(controls: Controls) -> Self {
        Self {
            controls,
            held: Vec::new(),
        }
    }

    /// Whether `button` is held.
    #[cfg(all(test, feature = "development"))]
    pub(crate) fn holds(&self, button: impl Into<Button>) -> bool {
        self.held.contains(&button.into())
    }

    /// Puts `button` down, `after` the last frame, or lets it go, as `down` says, and gives `input`
    /// the actions that it changes; nothing for one that is so already.
    pub(crate) fn set(
        &mut self,
        input: &mut InputQueue,
        button: Button,
        down: bool,
        after: Duration,
    ) {
        if self.held.contains(&button) == down {
            return;
        }
        let before = self.held.clone();
        if down {
            self.held.push(button);
        } else {
            self.held.retain(|held| *held != button);
        }
        let mut changed: Vec<Action> = Vec::new();
        for (bound, action, _) in &self.controls.bound {
            if *bound == button && !changed.contains(action) {
                changed.push(*action);
            }
        }
        for action in changed {
            let value = self.controls.value(action, &self.held);
            if value == self.controls.value(action, &before) {
                continue;
            }
            if self.controls.speed(action).is_some() {
                input.turn_after(action, value, after);
            } else {
                input.set_after(action, value, after);
            }
        }
    }

    /// Follows a key or a mouse button that `event`, which came `after` the last frame, puts down or
    /// lets go; every other event changes nothing, nor do the presses that the keyboard's
    /// auto-repeat sends. When `taken`, as when the presentation took the event for itself, a key
    /// put down is not followed, and one let go is, so that none stays held. The window's keys and
    /// buttons pair up ([`Event::Key`]): one still down when the window loses the focus is released
    /// then.
    pub(crate) fn follow(
        &mut self,
        input: &mut InputQueue,
        event: &Event,
        taken: bool,
        after: Duration,
    ) {
        let (button, state) = match event {
            Event::Key(key) if !key.repeat => (Button::Key(key.physical), key.state),
            Event::MouseButton { button, state } => (Button::Mouse(*button), *state),
            _ => return,
        };
        let down = state == ButtonState::Pressed;
        if !(down && taken) {
            self.set(input, button, down, after);
        }
    }
}

#[cfg(test)]
mod tests {
    use slime_platform::{Key, KeyEvent};
    use slime_sim::{Host, HostConfig, Input};

    use super::*;

    const REST: Action = Action::new("rest");
    const FORWARD: Action = Action::new("forward");
    const LOOK: Action = Action::new("look");

    /// A run's hands and its host, whose frames last one step.
    struct Run {
        hands: Hands,
        host: Host,
    }

    impl Run {
        fn new() -> Self {
            let controls = Controls::new()
                .button(REST, KeyCode::KeyE)
                .button(REST, MouseButton::Left)
                .axis(FORWARD, KeyCode::KeyW, KeyCode::KeyS)
                .turn(LOOK, KeyCode::ArrowLeft, KeyCode::ArrowRight, 2.0);
            Self {
                hands: Hands::new(controls),
                host: Host::new(&HostConfig {
                    fixed_step: Duration::from_millis(100),
                    ..HostConfig::default()
                }),
            }
        }

        /// Puts `button` down or lets it go.
        fn set(&mut self, button: impl Into<Button>, down: bool) {
            let input = self.host.input_mut();
            self.hands.set(input, button.into(), down, Duration::ZERO);
        }

        /// Follows `event`.
        fn follow(&mut self, event: &Event, taken: bool) {
            let input = self.host.input_mut();
            self.hands.follow(input, event, taken, Duration::ZERO);
        }

        /// The input of a frame of 100 ms.
        fn frame(&mut self) -> Input {
            self.host.frame(&mut (), Duration::from_millis(100));
            self.host.control().input().clone()
        }
    }

    #[test]
    fn a_button_is_held_while_any_of_its_keys_is_and_opposite_keys_cancel() {
        let mut run = Run::new();
        run.set(KeyCode::KeyE, true);
        run.set(MouseButton::Left, true);
        run.set(KeyCode::KeyW, true);
        let input = run.frame();
        assert!(input.held(REST) && input.pressed(REST));
        assert_eq!(input.value(FORWARD), 1.0);
        run.set(KeyCode::KeyE, false);
        run.set(KeyCode::KeyS, true);
        let input = run.frame();
        assert!(input.held(REST), "the mouse's button still holds it");
        assert!(!input.released(REST));
        assert_eq!(input.value(FORWARD), 0.0, "forward and back cancel");
        run.set(MouseButton::Left, false);
        run.set(KeyCode::KeyW, false);
        let input = run.frame();
        assert!(input.released(REST) && !input.held(REST));
        assert_eq!(input.value(FORWARD), -1.0);
    }

    #[test]
    fn a_key_that_turns_an_action_turns_it_at_its_speed_until_let_go() {
        let mut run = Run::new();
        run.set(KeyCode::ArrowLeft, true);
        assert!((run.frame().value(LOOK) - 0.2).abs() < 1e-6);
        let input = run.frame();
        assert!((input.value(LOOK) - 0.4).abs() < 1e-6);
        assert_eq!(input.rate(LOOK), 2.0);
        run.set(KeyCode::ArrowRight, true);
        let input = run.frame();
        assert!((input.value(LOOK) - 0.4).abs() < 1e-6, "both: it stands");
        assert_eq!(input.rate(LOOK), 0.0);
        run.set(KeyCode::ArrowLeft, false);
        assert!((run.frame().value(LOOK) - 0.2).abs() < 1e-6);
    }

    /// What the window reports reaches the game's actions, but the presses that the presentation
    /// took; a release always does, so that no key stays held.
    #[test]
    fn a_windows_keys_and_buttons_reach_the_input_but_the_presses_taken() {
        use ButtonState::{Pressed, Released};

        let key = |physical, state, repeat| {
            Event::Key(KeyEvent {
                physical,
                logical: Key::Unidentified,
                text: None,
                state,
                repeat,
            })
        };
        let left = |state| Event::MouseButton {
            button: MouseButton::Left,
            state,
        };
        let mut run = Run::new();
        // A key typed into a field of an overlay, and a click on a panel: neither held nor pressed.
        run.follow(&key(KeyCode::KeyW, Pressed, false), true);
        run.follow(&left(Pressed), true);
        // The keyboard's auto-repeat is no press, as one that began in the overlay's field.
        run.follow(&key(KeyCode::KeyW, Pressed, true), false);
        assert_eq!(run.frame().changes().count(), 0);
        run.follow(&key(KeyCode::KeyW, Pressed, false), false);
        run.follow(&left(Pressed), false);
        let input = run.frame();
        assert!(input.held(REST) && input.held(FORWARD));
        // Put down for the game, let go while the overlay takes the keyboard and the mouse.
        run.follow(&key(KeyCode::KeyW, Released, false), true);
        run.follow(&left(Released), true);
        let input = run.frame();
        assert!(input.released(REST) && input.released(FORWARD));
    }
}
