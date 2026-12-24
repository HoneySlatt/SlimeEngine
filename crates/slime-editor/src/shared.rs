//! What the editor's core and its window share: what the core writes for the window to show, and
//! the requests that the window makes of the core
//! (`docs/adr/0156-the-editors-window-and-its-operations.md`).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;

use slime_assets::{AssetId, CookedAssets};
use slime_channel::Author;
use slime_world::{Command, PersistentId};

use crate::eyes::Eyes;
use crate::history::HistoryStep;
use crate::program::Lighting;

/// The value that the core and the window share, on the thread that runs both.
pub(crate) type Shared = Rc<RefCell<State>>;

/// What the core shows the window, and what the window asks of the core.
#[derive(Debug, Default)]
pub(crate) struct State {
    /// The name of the editor's program, which the window's title says.
    pub(crate) program: &'static str,
    /// Whether the program has a window, which runs the window's operations.
    pub(crate) window: bool,
    /// Whether the window opens the system's dialogs: not in a program that a tool started with a
    /// token, whose agent gives paths and could not see a dialog on its own compositor
    /// (`docs/adr/0157-dialogs-the-cursor-held-and-the-gpus-identity.md`).
    pub(crate) dialogs: bool,
    /// The level's scene file, once it is open.
    pub(crate) level: Option<PathBuf>,
    /// The cooked data whose meshes the level places, which the viewport loads, once a level is
    /// open.
    pub(crate) assets: Option<CookedAssets>,
    /// How the viewport lights the level.
    pub(crate) lighting: Option<Lighting>,
    /// How many levels were opened in place of the first, each in a world of its own, which the
    /// window's world panel follows.
    pub(crate) opened: u64,
    /// The steps done, the oldest first, and the steps undone, the next to do again first.
    pub(crate) done: Vec<ShownStep>,
    pub(crate) undone: Vec<ShownStep>,
    /// How many steps the level's file does not hold ([`Editor::unwritten`](crate::Editor::unwritten)).
    pub(crate) unwritten: usize,
    /// What is selected.
    pub(crate) selection: Vec<PersistentId>,
    /// The levels opened last, the last first, by their whole paths.
    pub(crate) recent: Vec<PathBuf>,
    /// The file of the user's state directory that keeps which keys the user chose, Blender's way
    /// or not; none in tests and without a state directory.
    pub(crate) keys: Option<PathBuf>,
    /// The file of the user's state directory that keeps the flying speed last used in each level
    /// (`crate::speeds`); none in tests and without a state directory.
    pub(crate) speeds: Option<PathBuf>,
    /// The file of the user's state directory that keeps the window's layout
    /// (`docs/adr/0174-layouts-kept-floating-panels-and-closed-panels.md`); none in tests, the
    /// image tests among them, and without a state directory; and none from the window's start, so
    /// that nothing writes over it, when the project's default cannot be read, the file can be
    /// neither read nor set aside, or it holds a layout of a later format.
    pub(crate) layout: Option<PathBuf>,
    /// The project's default layout, which the program gives ([`Program::layout`]); none for the
    /// editor's own.
    ///
    /// [`Program::layout`]: crate::Program::layout
    pub(crate) default_layout: Option<&'static str>,
    /// Counted up each time the core changes what the window shows, and as the window shows
    /// another number of viewports (`view.split`): the window builds its interface again then.
    pub(crate) revision: u64,
    /// What the window tells the user, as the core said it: the first run's hint, a request that
    /// failed.
    pub(crate) notices: Vec<Notice>,
    /// The window's operations that the core was asked to run, which the window runs, each with its
    /// arguments and who asked it.
    pub(crate) window_operations: VecDeque<(&'static str, Vec<String>, Option<Author>)>,
    /// The prefabs that the level can place, the cooked data's scenes but the level, each by its
    /// asset ID and its name, the source file that it was cooked from, in their order, listed as
    /// the level opens (`docs/adr/0163-placing-prefabs-and-the-history-panel.md`).
    pub(crate) prefabs: Vec<(AssetId, String)>,
    /// Counted up each time the steps done or undone change, which the history panel follows.
    pub(crate) history: u64,
    /// The game that Play runs, as the toolbar shows it (`docs/adr/0164-play.md`).
    pub(crate) play: Playing,
    /// What Play's build of the game stands at, which the toolbar marks
    /// (`docs/adr/0166-building-the-game-again.md`).
    pub(crate) build: BuildMark,
    /// The last lines of the log of the game that Play ran, the oldest first, at most
    /// [`CONSOLE_LINES`], which the console shows; none before Play first ran.
    pub(crate) console: VecDeque<String>,
    /// Counted up each time lines come to the console, which it follows.
    pub(crate) console_revision: u64,
    /// Whether Play ran since the program started: the window shows the console then.
    pub(crate) played: bool,
    /// What the editor copied last ([`Editor::copy`](crate::Editor::copy)), which it pastes
    /// without a window, and which the window puts on the system's clipboard
    /// (`docs/adr/0162-creating-copying-and-arranging.md`).
    pub(crate) clipboard: Option<String>,
    /// How many copies the editor made, counted up at each, so that the window puts each on the
    /// system's clipboard once.
    pub(crate) copies: u64,
    /// What the window asks of the core, which the core answers at its next update.
    pub(crate) requests: VecDeque<Asked>,
    /// What the user hid and locked in the level open, forgotten when another opens
    /// (`docs/adr/0169-the-eye-and-the-lock.md`).
    pub(crate) eyes: Eyes,
}

/// How many lines of the game's log the console keeps.
pub(crate) const CONSOLE_LINES: usize = 500;

/// Where Play stands (`docs/adr/0164-play.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Playing {
    /// No game runs.
    #[default]
    Stopped,
    /// The game starts, and has not said where it listens yet.
    Starting,
    /// The game runs, its time paused or not, at a speed.
    Running { paused: bool, speed: f64 },
}

/// What Play's build of the game stands at, which the toolbar marks
/// (`docs/adr/0166-building-the-game-again.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BuildMark {
    /// No build runs, and the last one built the game.
    #[default]
    None,
    /// cargo builds the game.
    Building,
    /// cargo could not build the game, which plays on its last build.
    Failed,
    /// cargo built the game again, as its code changed, and the game started again.
    BuiltAgain,
}

/// Something that the window tells the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notice {
    /// Whether it tells of a failure, which stays until the user closes it.
    pub(crate) failure: bool,
    pub(crate) text: String,
}

/// A step of the history as its panel shows it.
#[derive(Clone, Debug)]
pub(crate) struct ShownStep {
    /// Its name.
    pub(crate) label: String,
    /// Who made it; none when it is not known.
    pub(crate) author: Option<Author>,
}

impl ShownStep {
    /// Whether `shown` are `steps`, in their order: compared without copying any, as the core
    /// asks after each request, however long the history.
    pub(crate) fn are<'h>(
        shown: &[Self],
        steps: impl ExactSizeIterator<Item = HistoryStep<'h>>,
    ) -> bool {
        shown.len() == steps.len()
            && shown
                .iter()
                .zip(steps)
                .all(|(shown, step)| shown.label == step.label && shown.author == step.made.author)
    }

    /// What the panel says of its author: an agent's name, cut and cleaned, as it may say anything,
    /// or that the author is not known; nothing for the person, whose steps the panel leaves bare.
    pub(crate) fn by(&self) -> Option<String> {
        match &self.author {
            Some(Author::Person) => None,
            Some(Author::Agent(agent)) => {
                Some(uwui::agents::consent::shown_name(&agent.agent.name))
            }
            Some(_) | None => Some("unknown author".to_owned()),
        }
    }
}

impl From<HistoryStep<'_>> for ShownStep {
    fn from(step: HistoryStep<'_>) -> Self {
        Self {
            label: step.label.to_owned(),
            author: step.made.author.clone(),
        }
    }
}

/// What the window asks of the core, and for whom: the person, or an agent that acts on the
/// window's interface or asked it to run an operation; none for an agent that is no longer known.
#[derive(Debug)]
pub(crate) struct Asked {
    pub(crate) request: Request,
    pub(crate) by: Option<Author>,
}

impl Asked {
    /// `request`, which the person makes.
    pub(crate) fn by_person(request: Request) -> Self {
        Self {
            request,
            by: Some(Author::Person),
        }
    }
}

/// What a person, through the window, or an agent, through the development channel, asks of the
/// core; one handler answers each ([`Session::handle`](crate::session::Session::handle)).
#[derive(Debug)]
pub(crate) enum Request {
    /// A step of commands given as text, whole or not at all, which selects `selection` after it
    /// if it is given.
    Step {
        label: String,
        commands: Vec<String>,
        selection: Option<Vec<PersistentId>>,
    },
    /// A step of commands given as values, whole or not at all, which selects `selection` after it
    /// if it is given: what the window's world panel changes, and what the operations make.
    Apply {
        label: String,
        commands: Vec<Command>,
        selection: Option<Vec<PersistentId>>,
    },
    /// Commands copied, pasted as a step labelled `label`
    /// ([`Editor::paste`](crate::Editor::paste)):
    /// what the window read on the system's clipboard, or what the editor copied.
    Paste {
        label: String,
        text: String,
    },
    Undo,
    Redo,
    /// The level, the history and the selection.
    History,
    /// What is selected, which is not a step.
    Select(Vec<PersistentId>),
    /// An entity hidden or shown again, which is not a step
    /// (`docs/adr/0169-the-eye-and-the-lock.md`).
    Hide {
        entity: PersistentId,
        hidden: bool,
    },
    /// An entity locked or unlocked, which is not a step.
    Lock {
        entity: PersistentId,
        locked: bool,
    },
    /// The level written back to its file.
    Write,
    /// The operations, listed.
    Operations,
    /// Where the game that Play runs listens, and its token.
    Played,
    /// An operation run by its name, with its arguments as text.
    Run {
        name: String,
        arguments: Vec<String>,
    },
    /// The commands of a person's gesture at this frame, applied live in place of those before
    /// ([`Editor::gesture`](crate::Editor::gesture)); the window's alone.
    Gesture(Vec<Command>),
    /// The gesture ended: what it applied last becomes one step, labelled so.
    EndGesture(String),
    /// The gesture cancelled, as Escape cancels it.
    CancelGesture,
}
