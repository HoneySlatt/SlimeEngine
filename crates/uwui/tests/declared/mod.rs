//! Actions declared for the tests of what runs them: shortcuts, the palette, notifications.

use uwui::declaration::{Actions, Declaration};

/// Actions without parameters, for agents too, each with its name for its label.
pub fn actions(names: &[&str]) -> Actions {
    Actions::new(names.iter().map(|&name| {
        let action = Declaration::new(name.to_owned(), name.to_owned(), "test");
        action.described("A test's.").for_agents()
    }))
    .expect("a set of actions")
}
