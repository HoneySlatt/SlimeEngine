//! The editor's operations: every action that its menus, its shortcuts, its palette and agents run,
//! each by its name (`docs/adr/0156-the-editors-window-and-its-operations.md`).

/// What an operation changes, which says whether it enters the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changes {
    /// It moves through the history, undoing or doing again a step, and enters it no more than
    /// that.
    History,
    /// The level's file, or which level is open.
    File,
    /// What is selected, which is not a step.
    Selection,
    /// The level, by a step of the history that it makes.
    Level,
    /// What the editor copied, and the system's clipboard.
    Clipboard,
    /// The game that Play runs.
    Play,
    /// What the editor's window shows, which a program without a window cannot run.
    Window,
    /// The program: quitting it.
    Program,
}

impl Changes {
    /// The word that names it to agents: `history`, `file`, `selection`, `level`, `clipboard`,
    /// `play`, `window`, `program`.
    pub fn word(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::File => "file",
            Self::Selection => "selection",
            Self::Level => "level",
            Self::Clipboard => "clipboard",
            Self::Play => "play",
            Self::Window => "window",
            Self::Program => "program",
        }
    }
}

/// An operation of the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operation {
    /// The name that runs it, which the menus, the table of shortcuts, the palette and agents
    /// give: `file.save`.
    pub name: &'static str,
    /// What a person reads in a menu or the palette: `Save`.
    pub label: &'static str,
    /// The names of its parameters, whose arguments it is run with, as text, in their order.
    pub parameters: &'static [&'static str],
    /// What it changes.
    pub changes: Changes,
}

/// The operation that turns the editor's listening for agents on or off: the person's alone, which
/// no agent runs, by its name nor through the interface.
pub(crate) const LISTEN_FOR_AGENTS: &str = "file.listen_for_agents";

/// Every operation of the editor, in the order in which agents read them. Their shortcuts are the
/// editor's table of shortcuts' ([`SHORTCUTS`]), the one place that binds keys.
pub const OPERATIONS: &[Operation] = &[
    Operation {
        name: "file.choose",
        label: "Open a level…",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "file.open",
        label: "Open a level",
        parameters: &["path"],
        changes: Changes::File,
    },
    Operation {
        name: "file.save",
        label: "Save",
        parameters: &[],
        changes: Changes::File,
    },
    // The files of a level (`docs/adr/0362-levels-of-several-files.md`).
    Operation {
        name: "file.new_part",
        label: "Make a file of the level",
        parameters: &["name"],
        changes: Changes::Level,
    },
    Operation {
        name: "file.name_part",
        label: "Make a file of the level…",
        parameters: &[],
        changes: Changes::Window,
    },
    // The person's door to agents that the editor did not start: each that comes is asked about
    // (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`).
    Operation {
        name: LISTEN_FOR_AGENTS,
        label: "Listen for agents",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "file.quit",
        label: "Quit",
        parameters: &[],
        changes: Changes::Program,
    },
    Operation {
        name: "edit.undo",
        label: "Undo",
        parameters: &[],
        changes: Changes::History,
    },
    Operation {
        name: "edit.redo",
        label: "Redo",
        parameters: &[],
        changes: Changes::History,
    },
    Operation {
        name: "edit.select_none",
        label: "Select nothing",
        parameters: &[],
        changes: Changes::Selection,
    },
    Operation {
        name: "edit.create",
        label: "Create an entity",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.delete",
        label: "Delete",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.duplicate",
        label: "Duplicate",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.copy",
        label: "Copy",
        parameters: &[],
        changes: Changes::Clipboard,
    },
    Operation {
        name: "edit.paste",
        label: "Paste",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.group",
        label: "Group",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.repeat",
        label: "Repeat the last operation",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.nudge_left",
        label: "Nudge left",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.nudge_right",
        label: "Nudge right",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.nudge_forward",
        label: "Nudge forward",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.nudge_back",
        label: "Nudge back",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.nudge_up",
        label: "Nudge up",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.nudge_down",
        label: "Nudge down",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.choose_prefab",
        label: "Place a prefab…",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "edit.place",
        label: "Place a prefab",
        parameters: &["prefab"],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.go_to_step",
        label: "Go to a step of the history",
        parameters: &["steps"],
        changes: Changes::History,
    },
    Operation {
        name: "edit.drop",
        label: "Drop on what lies below",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.drop_bottom",
        label: "Drop its bottom on what lies below",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "edit.handles_move",
        label: "Move",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "edit.handles_turn",
        label: "Turn",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "edit.handles_scale",
        label: "Scale",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "edit.handles_local",
        label: "Handles in the selection's axes",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "edit.snap",
        label: "Snap",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "play.start",
        label: "Play",
        parameters: &[],
        changes: Changes::Play,
    },
    Operation {
        name: "play.pause",
        label: "Pause or resume",
        parameters: &[],
        changes: Changes::Play,
    },
    Operation {
        name: "play.step",
        label: "Step",
        parameters: &[],
        changes: Changes::Play,
    },
    Operation {
        name: "play.speed",
        label: "Speed of game time",
        parameters: &["speed"],
        changes: Changes::Play,
    },
    Operation {
        name: "play.stop",
        label: "Stop",
        parameters: &[],
        changes: Changes::Play,
    },
    Operation {
        name: "view.frame_selection",
        label: "Frame the selection",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.shade_lit",
        label: "Lit",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.shade_base_color",
        label: "Base color",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.shade_light",
        label: "Light alone",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.shade_normals",
        label: "Normals",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.shade_shadows",
        label: "Shadows",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.wireframe",
        label: "Wireframe of the selection",
        parameters: &[],
        changes: Changes::Window,
    },
    // The hierarchy's (`docs/adr/0167-the-hierarchy.md`).
    Operation {
        name: "edit.rename",
        label: "Rename",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "hierarchy.previous",
        label: "Select the row above",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "hierarchy.next",
        label: "Select the row below",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "hierarchy.fold",
        label: "Fold, or select the parent",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "hierarchy.unfold",
        label: "Unfold, or select the first child",
        parameters: &[],
        changes: Changes::Window,
    },
    // Rearranging it (`docs/adr/0168-rearranging-the-hierarchy.md`).
    Operation {
        name: "hierarchy.move_up",
        label: "Move up among the siblings",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "hierarchy.move_down",
        label: "Move down among the siblings",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "hierarchy.outdent",
        label: "Move out of the parent",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "hierarchy.indent",
        label: "Move into the sibling above",
        parameters: &[],
        changes: Changes::Level,
    },
    Operation {
        name: "hierarchy.move_to_file",
        label: "Move to a file of the level",
        parameters: &["file"],
        changes: Changes::Level,
    },
    Operation {
        name: "hierarchy.choose_file",
        label: "Move to a file of the level…",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.split",
        label: "Two viewports",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.move_panel",
        label: "Move a panel",
        parameters: &["panel", "to"],
        changes: Changes::Window,
    },
    Operation {
        name: "view.close_panel",
        label: "Close a panel",
        parameters: &["panel"],
        changes: Changes::Window,
    },
    Operation {
        name: "view.open_panel",
        label: "Open a panel",
        parameters: &["panel"],
        changes: Changes::Window,
    },
    Operation {
        name: "view.reset_layout",
        label: "Reset layout",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.keys_default",
        label: "Keys of most editors",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.keys_blender",
        label: "Keys of Blender",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.palette",
        label: "Find an operation",
        parameters: &[],
        changes: Changes::Window,
    },
    Operation {
        name: "view.shortcuts",
        label: "Show the shortcuts",
        parameters: &[],
        changes: Changes::Window,
    },
];

/// The editor's table of shortcuts, a document of `uwui`'s notation
/// (`uwui::shortcuts`), whose every command is an operation's name, but those of the scope
/// `viewport`, which say what the buttons of the mouse do over the viewport.
pub const SHORTCUTS: &str = include_str!("../editor.keys.kdl");

/// What Blender's way changes of [`SHORTCUTS`], laid over it when a person turns it on, *View* >
/// *Keys of Blender* (`view.keys_blender`): the middle button orbits, Alt and a click go through
/// what lies behind, and a few keys are Blender's
/// (`docs/adr/0160-two-viewports-and-blenders-way.md`).
pub const BLENDER_SHORTCUTS: &str = include_str!("../editor-blender.keys.kdl");

/// The operation named `name`, if there is one.
pub fn operation(name: &str) -> Option<&'static Operation> {
    OPERATIONS.iter().find(|operation| operation.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_has_a_name_of_its_own() {
        for (place, operation) in OPERATIONS.iter().enumerate() {
            assert!(
                OPERATIONS[..place]
                    .iter()
                    .all(|before| before.name != operation.name),
                "{} twice",
                operation.name
            );
            assert_eq!(super::operation(operation.name), Some(operation));
        }
        assert_eq!(operation("file.nothing"), None);
    }
}
