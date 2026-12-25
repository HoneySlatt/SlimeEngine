//! What an agent does to the editor's window moves no focus from what asks the person, and puts
//! nothing of the person's alone under the person's next key.

use slime_channel::interface::{Action as AgentAction, Request as InterfaceRequest};
use slime_channel::page::Page;

use super::*;

/// What the agent that may act does to the interface, answered as `slime-app` answers it.
fn asks(yard: &mut Yard, element: &str, action: AgentAction) -> Result<(), String> {
    let request = InterfaceRequest::Act {
        element: element.to_owned(),
        action,
    };
    let page = Page::new(100, 1 << 20);
    uwui::agents::answer(&mut yard.model.ui, &request, AGENT, page, || false)
        .map(drop)
        .map_err(|fault| fault.message)
}

/// Runs the operation `name` as the agent that may act does.
fn agent_runs(yard: &mut Yard, name: &str) {
    agent_runs_with(yard, name, &[]);
}

/// Runs the operation `name` with `words`, as [`agent_runs`] does.
fn agent_runs_with(yard: &mut Yard, name: &str, words: &[&str]) {
    yard.session
        .handle(
            yard.host.world_mut(),
            Request::run(name, words),
            Some(Author::Agent(agent("claude-code", AGENT))),
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
}

/// The bar of a proposal shown, past its half second, the person's focus on *Keep*.
fn on_keep(yard: &mut Yard) -> ElementId {
    yard.frame_at(0);
    yard.frame_at(60_000);
    yard.frame_at(60_100);
    let proposal = yard.propose(&[named("new well")]);
    yard.look(proposal, Side::Proposed);
    yard.frame_at(61_000);
    yard.frame_at(62_000);
    let keep = yard.button("Keep").expect("shown");
    yard.model.ui.set_focus(Some(keep));
    keep
}

/// An agent gives the focus to the palette's first row, then searches, so that the same row runs
/// what lets agents in: the person's next Enter runs nothing.
#[test]
fn an_agent_never_has_the_person_s_enter_listen_for_agents() {
    let mut yard = Yard::new("agent focus enter");
    yard.frame_at(0);
    agent_runs(&mut yard, "view.palette");
    yard.frame_at(1_000);
    assert!(yard.model.ui.palette_open());
    asks(&mut yard, "palette/palette/commands/#0", AgentAction::Focus).expect("a row");
    let value = "listen for agents".to_owned();
    let search = AgentAction::SetValue { value };
    asks(&mut yard, "palette/palette/search", search).expect("its field");
    yard.frame_at(2_000);
    yard.frame_at(60_000);
    yard.key(Key::Named(NamedKey::Enter), false);
    yard.frame_at(60_100);
    yard.frame_at(60_200);
    assert_eq!(yard.model.agents_wanted, None, "the person's Enter");
}

/// An agent presses a menu of the bar, *File*.
#[test]
fn an_agent_s_menu_leaves_the_focus_on_keep() {
    let mut yard = Yard::new("agent focus menu");
    let keep = on_keep(&mut yard);
    let bar = yard.model.bar[0].0;
    yard.model.ui.act(Action {
        element: Some(bar),
        kind: ActionKind::Press,
        origin: Origin::Agent(AGENT),
    });
    yard.frame_at(63_000);
    yard.frame_at(64_000);
    assert_eq!(yard.model.ui.focus(), Some(keep));
}

/// An agent's `edit.rename` opens a field, which takes no focus from *Keep*.
#[test]
fn an_agent_s_rename_leaves_the_focus_on_keep() {
    let mut yard = Yard::new("agent focus rename");
    let keep = on_keep(&mut yard);
    yard.session
        .handle(
            yard.host.world_mut(),
            Request::Select(vec!["yard/well".parse().expect("an identity")]),
            Some(Author::Agent(agent("claude-code", AGENT))),
        )
        .expect("selected");
    yard.frame_at(62_500);
    assert_eq!(yard.model.ui.focus(), Some(keep), "a selection alone");
    agent_runs(&mut yard, "edit.rename");
    yard.frame_at(63_000);
    yard.frame_at(64_000);
    assert_eq!(yard.model.ui.focus(), Some(keep));
}

/// An agent's `file.choose` opens a dialog.
#[test]
fn an_agent_s_dialog_leaves_the_focus_on_keep() {
    let mut yard = Yard::new("agent focus dialog");
    let keep = on_keep(&mut yard);
    agent_runs(&mut yard, "file.choose");
    yard.frame_at(63_000);
    yard.frame_at(64_000);
    assert_eq!(yard.model.ui.focus(), Some(keep));
}

/// An agent's palette opens.
#[test]
fn an_agent_s_palette_leaves_the_focus_on_keep() {
    let mut yard = Yard::new("agent focus palette");
    let keep = on_keep(&mut yard);
    agent_runs(&mut yard, "view.palette");
    yard.frame_at(63_000);
    yard.frame_at(64_000);
    assert_eq!(yard.model.ui.focus(), Some(keep));
}

/// The hierarchy's arrows, run by an agent.
#[test]
fn an_agent_s_arrows_leave_the_focus_on_keep() {
    let mut yard = Yard::new("agent focus arrows");
    let keep = on_keep(&mut yard);
    agent_runs(&mut yard, "hierarchy.next");
    yard.frame_at(63_000);
    yard.frame_at(64_000);
    assert_eq!(yard.model.ui.focus(), Some(keep));
}

/// An agent's `file.name_part` opens a layer with a field, and its `hierarchy.choose_file` the
/// palette.
#[test]
fn an_agent_s_file_of_the_level_leaves_the_focus_on_keep() {
    for name in ["file.name_part", "hierarchy.choose_file"] {
        let mut yard = Yard::new(&format!("agent focus {name}"));
        agent_runs_with(&mut yard, "file.new_part", &["north"]);
        let selected = vec!["yard/well".parse().expect("an identity")];
        yard.person(Request::Select(selected)).expect("selected");
        let keep = on_keep(&mut yard);
        agent_runs(&mut yard, name);
        yard.frame_at(63_000);
        yard.frame_at(64_000);
        let ui = &yard.model.ui;
        assert!(ui.palette_open() || ui.element_by_path("choose").is_some());
        assert_eq!(ui.focus(), Some(keep), "{name}");
    }
}
