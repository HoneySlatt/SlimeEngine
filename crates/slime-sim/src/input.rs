//! The input as data: the keys and mouse buttons held, and those pressed and released since the
//! last frame (`docs/adr/0107-the-execution-model.md`).

use slime_input::{KeyCode, MouseButton};

/// The keys and mouse buttons held, and those pressed and released since the last frame: what a
/// game's simulation reads of the player's hands, as data, whether they come from the keyboard and
/// the mouse or from a test's script (`docs/adr/0107-the-execution-model.md`).
///
/// The [`Host`](crate::Host) holds it, and ends each frame with [`Input::end_frame`], after the
/// simulation has read it. What drives the host fills it between frames, by pressing and releasing
/// the keys: `slime-app` as its window reports them, a test or a tool from its script.
///
/// ```
/// use slime_sim::{Input, KeyCode};
///
/// let mut input = Input::default();
/// input.keys_mut().press(KeyCode::KeyW);
/// assert!(input.keys().held(KeyCode::KeyW) && input.keys().pressed(KeyCode::KeyW));
/// input.end_frame();
/// // Still held, no longer pressed in this frame.
/// assert!(input.keys().held(KeyCode::KeyW) && !input.keys().pressed(KeyCode::KeyW));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Input {
    keys: Buttons<KeyCode>,
    mouse: Buttons<MouseButton>,
}

impl Input {
    /// The keys, by their position on the keyboard ([`KeyCode`]).
    pub fn keys(&self) -> &Buttons<KeyCode> {
        &self.keys
    }

    /// The keys, to press and release them: what a host that has no keyboard, such as a test, does.
    pub fn keys_mut(&mut self) -> &mut Buttons<KeyCode> {
        &mut self.keys
    }

    /// The mouse buttons.
    pub fn mouse(&self) -> &Buttons<MouseButton> {
        &self.mouse
    }

    /// The mouse buttons, to press and release them.
    pub fn mouse_mut(&mut self) -> &mut Buttons<MouseButton> {
        &mut self.mouse
    }

    /// Ends a frame: the keys and buttons pressed and released in it are no longer, and those held
    /// stay held.
    pub fn end_frame(&mut self) {
        self.keys.end_frame();
        self.mouse.end_frame();
    }
}

/// Which buttons of one kind, keys or mouse buttons, are held, and which were pressed and released
/// since the last frame ([`Input::end_frame`]). A button pressed and released within one frame
/// reads as pressed and as released in it, and not as held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buttons<B> {
    /// In the order they went down.
    held: Vec<B>,
    pressed: Vec<B>,
    released: Vec<B>,
}

impl<B> Default for Buttons<B> {
    fn default() -> Self {
        Self {
            held: Vec::new(),
            pressed: Vec::new(),
            released: Vec::new(),
        }
    }
}

impl<B: Copy + PartialEq> Buttons<B> {
    /// Whether `button` is down.
    pub fn held(&self, button: B) -> bool {
        self.held.contains(&button)
    }

    /// Whether `button` went down in this frame.
    pub fn pressed(&self, button: B) -> bool {
        self.pressed.contains(&button)
    }

    /// Whether `button` went up in this frame.
    pub fn released(&self, button: B) -> bool {
        self.released.contains(&button)
    }

    /// The buttons down, in the order they went down.
    pub fn all_held(&self) -> &[B] {
        &self.held
    }

    /// Puts `button` down, pressed in this frame; nothing changes if it is down already.
    pub fn press(&mut self, button: B) {
        if !self.held(button) {
            self.held.push(button);
            self.pressed.push(button);
        }
    }

    /// Lets `button` go, released in this frame; nothing changes if it is not down.
    pub fn release(&mut self, button: B) {
        if let Some(index) = self.held.iter().position(|&held| held == button) {
            self.held.remove(index);
            self.released.push(button);
        }
    }

    fn end_frame(&mut self) {
        self.pressed.clear();
        self.released.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_held_stays_held_from_frame_to_frame_until_released() {
        let mut input = Input::default();
        input.keys_mut().press(KeyCode::KeyW);
        assert!(input.keys().held(KeyCode::KeyW));
        assert!(input.keys().pressed(KeyCode::KeyW));
        input.end_frame();
        // Put down again while it is down, it is not pressed again.
        input.keys_mut().press(KeyCode::KeyW);
        assert!(input.keys().held(KeyCode::KeyW));
        assert!(!input.keys().pressed(KeyCode::KeyW));
        input.end_frame();
        input.keys_mut().release(KeyCode::KeyW);
        assert!(!input.keys().held(KeyCode::KeyW));
        assert!(input.keys().released(KeyCode::KeyW));
        input.end_frame();
        assert_eq!(input, Input::default());
    }

    #[test]
    fn a_key_pressed_and_released_within_a_frame_reads_as_both_and_not_as_held() {
        let mut input = Input::default();
        input.keys_mut().press(KeyCode::KeyE);
        input.keys_mut().release(KeyCode::KeyE);
        assert!(input.keys().pressed(KeyCode::KeyE));
        assert!(input.keys().released(KeyCode::KeyE));
        assert!(!input.keys().held(KeyCode::KeyE));
    }

    #[test]
    fn mouse_buttons_are_apart_from_keys_and_in_the_order_they_went_down() {
        let mut input = Input::default();
        for button in [MouseButton::Right, MouseButton::Left] {
            input.mouse_mut().press(button);
        }
        assert_eq!(
            input.mouse().all_held(),
            [MouseButton::Right, MouseButton::Left]
        );
        assert!(input.keys().all_held().is_empty());
        // A release of what is not down, as a script may send, changes nothing.
        input.keys_mut().release(KeyCode::KeyA);
        assert!(!input.keys().released(KeyCode::KeyA));
    }
}
