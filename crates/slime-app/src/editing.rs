//! What the run drives: a game's rules alone, or an editor's, which also answer what tools ask of
//! an editor through the development channel.

#[cfg(feature = "development")]
use std::path::Path;
#[cfg(feature = "development")]
use std::time::Instant;

#[cfg(feature = "development")]
use slime_sim::AppError;
use slime_sim::Simulation;
#[cfg(feature = "development")]
use slime_world::{Command, SceneLibrary, World};

/// Why a simulation that is not an editor answers nothing of what a tool asks of an editor.
#[cfg(feature = "development")]
const NOT_AN_EDITOR: &str = "the program is not an editor: it plays its level, and edits none";

/// The simulation of an editor, which answers what tools and agents ask of it through the
/// development channel (`docs/adr/0122-the-development-channel.md`,
/// `docs/adr/0135-the-editors-program.md`): what [`run_editor`](crate::run_editor) runs. A game
/// implements [`Simulation`] alone, which knows neither agents nor the channel.
#[cfg(feature = "development")]
pub trait Editing: Simulation {
    /// Applies `command`, which a tool sent through the development channel, made by `author`: an
    /// editor keeps the author with the step. By default, as [`Simulation::apply`], whose rules
    /// hold for all.
    ///
    /// # Errors
    ///
    /// As [`Simulation::apply`].
    fn apply_for(
        &mut self,
        world: &mut World,
        command: &Command,
        author: &slime_channel::Author,
    ) -> Result<(), AppError> {
        let _ = author;
        self.apply(world, command)
    }

    /// Answers what a tool asks of an editor through the development channel, `author` the agent
    /// that asks, at the start of a frame (`docs/adr/0135-the-editors-program.md`). A page of a
    /// list that it gives, the journal's, is bounded by `page`, the request's, and by `time_up`,
    /// which says whether the page's share of the frame's start has passed
    /// (`slime_channel::page::Pager`). A fault that keeps its code, as a stale cursor, is answered
    /// as [`Reply::Failed`](slime_channel::Reply).
    ///
    /// # Errors
    ///
    /// Why it cannot answer, which a tool reads as a refusal.
    fn edit(
        &mut self,
        world: &mut World,
        edit: &slime_channel::Edit,
        author: &slime_channel::Author,
        page: slime_channel::page::Page,
        time_up: &mut dyn FnMut() -> bool,
    ) -> Result<slime_channel::Reply, AppError>;

    /// Answers what a tool asks of an editor that waits, a page of the journal from its end or a
    /// proposal, with `wait` ([`Edit::Journal`](slime_channel::Edit::Journal),
    /// [`Edit::Proposal`](slime_channel::Edit::Proposal)): `None` while what it waits for has
    /// not come, which the development channel asks again in each frame that runs, once its phases
    /// ran, until it gives a reply, its tool cancels it or its connection closes. It only reads:
    /// the channel asks it as often as it likes. Its page and `time_up` are as
    /// [`edit`](Self::edit)'s; a fault that keeps its code is answered as
    /// [`Reply::Failed`](slime_channel::Reply)
    /// (`docs/adr/0310-the-journals-wait-answered-once-the-simulation-ran-through-a-read-of-its-own-its-tool-gives-end.md`).
    ///
    /// # Errors
    ///
    /// Why it cannot answer, which a tool reads as a refusal.
    fn wait(
        &self,
        edit: &slime_channel::Edit,
        page: slime_channel::page::Page,
        time_up: &mut dyn FnMut() -> bool,
    ) -> Result<Option<slime_channel::Reply>, AppError>;

    /// The person took away, at the prompt or the mark, what `agent`, carried by `client`, may do
    /// here, down to `limit`, at the start of a frame: an editor takes it away in the game that it
    /// plays too
    /// (`docs/adr/0360-the-person-chooses-look-or-act-a-lowering-kept-with-the-grant-a-detach-for-the-run-the-played-game-follows.md`).
    /// By default, nothing.
    fn limit_agent(
        &mut self,
        agent: &slime_channel::Named,
        client: &slime_channel::Named,
        limit: slime_channel::AgentLimit,
    ) {
        let _ = (agent, client, limit);
    }

    /// Until when a step that an agent proposes waits, checking the last one having taken long: the
    /// development channel keeps the proposals in a line of their own, gives one a frame at most,
    /// the sessions taking turns, once no edit waits, and asks for a frame at that time, so that no
    /// proposal holds up what the agents that act change
    /// (`docs/adr/0377-an-agent-proposes-a-step-shown-on-a-copy-of-the-world-kept-whole-by-the-person-alone.md`).
    /// By default, none waits.
    fn proposals_wait(&self) -> Option<Instant> {
        None
    }

    /// Which agents' sessions are still there, `here` saying so of each by its number, at the start
    /// of each frame of a run that has a development channel: what an editor holds for a session,
    /// a step that it proposed, goes with it
    /// (`docs/adr/0377-an-agent-proposes-a-step-shown-on-a-copy-of-the-world-kept-whole-by-the-person-alone.md`).
    /// By default, nothing.
    fn sessions(&mut self, here: &dyn Fn(u64) -> bool) {
        let _ = here;
    }

    /// Whether what a tool asks of an editor that changes its level or what it selects waits: as
    /// an editor's requests do while a person's gesture is under way
    /// (`docs/adr/0161-the-open-step-and-the-handles.md`). The development channel keeps them, the
    /// editor's requests but those that read its history, its journal, its operations or the game
    /// that it plays, and the values set and commands applied, in their order, and answers them at
    /// the first frame at which it no longer does, through [`edit`](Self::edit) and
    /// [`apply_for`](Self::apply_for); the tool waits meanwhile. What a tool reads is answered at
    /// once. By default, never.
    fn edits_wait(&self) -> bool {
        false
    }
}

/// The rules that a run drives, with what the development channel asks of them: a game's, which
/// refuse what only an editor answers, or an editor's.
pub(crate) enum Rules<'a> {
    /// [`run`](crate::run)'s.
    Game(&'a mut dyn Simulation),
    /// [`run_editor`](crate::run_editor)'s.
    #[cfg(feature = "development")]
    Editor(&'a mut dyn Editing),
}

impl Rules<'_> {
    /// What the host runs.
    pub(crate) fn simulation(&mut self) -> &mut dyn Simulation {
        match self {
            Self::Game(game) => *game,
            #[cfg(feature = "development")]
            Self::Editor(editor) => *editor,
        }
    }
}

#[cfg(feature = "development")]
impl Rules<'_> {
    /// [`Simulation::save`].
    pub(crate) fn save(&mut self, world: &World, file: &Path) -> Result<(), AppError> {
        self.simulation().save(world, file)
    }

    /// [`Simulation::load`].
    pub(crate) fn load(&mut self, world: &mut World, file: &Path) -> Result<(), AppError> {
        self.simulation().load(world, file)
    }

    /// [`Simulation::scenes`].
    pub(crate) fn scenes(&mut self) -> Option<&mut SceneLibrary> {
        self.simulation().scenes()
    }

    /// [`Editing::apply_for`]; a game applies the command as any other.
    pub(crate) fn apply_for(
        &mut self,
        world: &mut World,
        command: &Command,
        author: &slime_channel::Author,
    ) -> Result<(), AppError> {
        match self {
            Self::Game(game) => game.apply(world, command),
            Self::Editor(editor) => editor.apply_for(world, command, author),
        }
    }

    /// [`Editing::edit`], which a game refuses.
    pub(crate) fn edit(
        &mut self,
        world: &mut World,
        edit: &slime_channel::Edit,
        author: &slime_channel::Author,
        page: slime_channel::page::Page,
        time_up: &mut dyn FnMut() -> bool,
    ) -> Result<slime_channel::Reply, AppError> {
        match self {
            Self::Game(_) => Err(NOT_AN_EDITOR.into()),
            Self::Editor(editor) => editor.edit(world, edit, author, page, time_up),
        }
    }

    /// [`Editing::wait`], which a game refuses.
    pub(crate) fn wait(
        &self,
        edit: &slime_channel::Edit,
        page: slime_channel::page::Page,
        time_up: &mut dyn FnMut() -> bool,
    ) -> Result<Option<slime_channel::Reply>, AppError> {
        match self {
            Self::Game(_) => Err(NOT_AN_EDITOR.into()),
            Self::Editor(editor) => editor.wait(edit, page, time_up),
        }
    }

    /// [`Editing::limit_agent`]; a game has no other program to tell.
    pub(crate) fn limit_agent(
        &mut self,
        agent: &slime_channel::Named,
        client: &slime_channel::Named,
        limit: slime_channel::AgentLimit,
    ) {
        if let Self::Editor(editor) = self {
            editor.limit_agent(agent, client, limit);
        }
    }

    /// [`Editing::proposals_wait`]; a game refuses a proposal at once.
    pub(crate) fn proposals_wait(&self) -> Option<Instant> {
        match self {
            Self::Game(_) => None,
            Self::Editor(editor) => editor.proposals_wait(),
        }
    }

    /// [`Editing::sessions`]; a game holds nothing for a session.
    pub(crate) fn sessions(&mut self, here: &dyn Fn(u64) -> bool) {
        if let Self::Editor(editor) = self {
            editor.sessions(here);
        }
    }

    /// [`Editing::edits_wait`]; a game's never wait.
    pub(crate) fn edits_wait(&self) -> bool {
        match self {
            Self::Game(_) => false,
            Self::Editor(editor) => editor.edits_wait(),
        }
    }
}

#[cfg(all(test, feature = "development"))]
mod tests {
    use super::*;

    #[test]
    fn a_simulation_that_is_not_an_editor_refuses_what_a_tool_asks_of_an_editor() {
        let mut world = World::new();
        let mut game = ();
        let mut rules = Rules::Game(&mut game);
        let refused = rules.edit(
            &mut world,
            &slime_channel::Edit::Undo,
            &slime_channel::Author::Person,
            slime_channel::page::Page::new(1, usize::MAX),
            &mut || false,
        );
        let refused = refused.expect_err("refused");
        assert_eq!(refused.to_string(), NOT_AN_EDITOR);
        let refused = rules.wait(
            &slime_channel::Edit::Undo,
            slime_channel::page::Page::new(1, usize::MAX),
            &mut || false,
        );
        assert_eq!(refused.expect_err("refused").to_string(), NOT_AN_EDITOR);
    }
}
