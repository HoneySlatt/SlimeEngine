//! The application's menu bar: the menus that a person finds in every application of macOS, those of
//! uwui's own actions coming with them
//! (`docs/adr/0361-an-application-without-a-window-on-macos-alone-its-usual-menus-the-systems-full-screen.md`).
//!
//! AppKit does what each item says: it asks the application's delegate to quit, as the Dock does,
//! and the window in use to close, whose delegate asks the host; it greys what has no window to act
//! on, names full screen's item after what it does, and lists the windows in the menu *Window*.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem, NSRunningApplication,
};
use objc2_foundation::NSString;

/// An item: its title, what it asks, and its key with the modifiers held, none for no key.
type Item<'a> = (&'a str, Sel, &'a str, NSEventModifierFlags);

/// Gives `app`, launched, its menu bar, unless the program gave it one: AppKit gives one of its own
/// to an application without any, which holds the application's name and nothing to do.
pub(super) fn set(app: &NSApplication, mtm: MainThreadMarker) {
    if app.mainMenu().is_some_and(|bar| bar.numberOfItems() > 1) {
        return;
    }
    let command = NSEventModifierFlags::Command;
    let name = NSRunningApplication::currentApplication()
        .localizedName()
        .map(|name| name.to_string())
        .unwrap_or_default();
    let (hide, quit) = (format!("Hide {name}"), format!("Quit {name}"));
    let bar = NSMenu::new(mtm);
    // The first takes the application's name, whatever its title.
    add(
        &bar,
        &name,
        &[
            Some((&hide, sel!(hide:), "h", command)),
            Some((
                "Hide Others",
                sel!(hideOtherApplications:),
                "h",
                command | NSEventModifierFlags::Option,
            )),
            Some(("Show All", sel!(unhideAllApplications:), "", command)),
            None,
            Some((&quit, sel!(terminate:), "q", command)),
        ],
    );
    add(
        &bar,
        "File",
        &[Some(("Close Window", sel!(performClose:), "w", command))],
    );
    let windows = add(
        &bar,
        "Window",
        &[
            Some(("Minimize", sel!(performMiniaturize:), "m", command)),
            Some(("Zoom", sel!(performZoom:), "", command)),
            Some((
                "Enter Full Screen",
                sel!(toggleFullScreen:),
                "f",
                command | NSEventModifierFlags::Control,
            )),
            None,
            Some(("Bring All to Front", sel!(arrangeInFront:), "", command)),
        ],
    );
    app.setMainMenu(Some(&bar));
    app.setWindowsMenu(Some(&windows));
}

/// Adds the menu `title` of `items` to `bar`, a line between two groups for each none.
fn add(bar: &NSMenu, title: &str, items: &[Option<Item<'_>>]) -> Retained<NSMenu> {
    let mtm = bar.mtm();
    let title = NSString::from_str(title);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &title);
    for item in items {
        let item = item.map_or_else(
            || NSMenuItem::separatorItem(mtm),
            |(title, action, key, held)| {
                // SAFETY: each action is one of AppKit's own, which takes its sender.
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(title),
                        Some(action),
                        &NSString::from_str(key),
                    )
                };
                item.setKeyEquivalentModifierMask(held);
                item
            },
        );
        menu.addItem(&item);
    }
    let holder = NSMenuItem::new(mtm);
    holder.setTitle(&title);
    holder.setSubmenu(Some(&menu));
    bar.addItem(&holder);
    menu
}
