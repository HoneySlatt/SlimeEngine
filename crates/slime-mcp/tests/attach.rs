//! Agents that attach to a program already running, as its person consents, through the engine's
//! MCP server
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`):
//! the `interface` example, started with `UWUI_AGENTS=listen` as a person would, is listed by
//! `list_programs`; an agent's `attach_program` waits until the person allows it, by the keys
//! through the compositor's seat, Tab to *Allow this time* and Enter, then drives it; a second
//! agent's `attach_program` waits while the first, attached, sends `accept`, which leaves the
//! prompt as it is, and is refused by the person, then refused at once for the run. The first gives
//! no command by its name, nor saves nor minimizes the program, which it did not start. *Always allow
//! this agent* gives the first a grant, which lets it in without a prompt once the example runs
//! again; once the example ends under it, the server never attaches again by itself. A capture of
//! the window leaves the mark out: the two that the agent takes, allowed this time then always,
//! hold the same pixels where the mark lies, though it then shows a button more.
//!
//! It needs a Wayland compositor that takes a person's keys, its input served on the socket that
//! `SLIME_COMPOSITOR_INPUT` names (`scripts/compositor-input.py`), the example built
//! (`cargo build --example interface`) and the examples' assets cooked, in the directory that its
//! first argument names, or `target/cooked/examples`: `scripts/check.sh` runs it in a headless Yuna
//! with lavapipe. It is not in the default run of `cargo test` (`test = false` in Cargo.toml), and
//! has no harness, so that its failures print once.

#[path = "common/session.rs"]
mod session;

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use session::{Session, image, server};

/// How long the person takes to see the prompt before answering: past its half second without
/// actions, and the window's focus's.
const SEEING: Duration = Duration::from_secs(2);

/// Gives the compositor the person's keys, through the tool of its family.
fn keys(workspace: &Path, keys: &[&str]) {
    for key in keys {
        let status = Command::new(workspace.join("scripts/compositor-input.py"))
            .args(["key", key])
            .status()
            .expect("scripts/compositor-input.py runs");
        assert!(status.success(), "key {key}: {status}");
        thread::sleep(Duration::from_millis(200));
    }
}

/// The example, started as a person would in `workspace`, listening for agents, its state in
/// `state`, its log in `log`.
fn example(workspace: &Path, example: &Path, assets: &Path, state: &Path, log: &Path) -> Child {
    Command::new(example)
        .current_dir(workspace)
        .arg("--assets")
        .arg(assets)
        .env("UWUI_AGENTS", "listen")
        .env("XDG_STATE_HOME", state)
        .env("LOCALAPPDATA", state)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(log).expect("the log"))
        .spawn()
        .expect("the example starts")
}

/// Where the example listens, once `list_programs` lists it.
fn listed(session: &mut Session, log: &Path) -> String {
    let until = Instant::now() + Duration::from_secs(300);
    loop {
        let (said, _) = session.tool("list_programs", json!({}));
        if let Some(line) = said
            .iter()
            .flat_map(|text| text.lines())
            .find(|line| line.starts_with("interface "))
        {
            return line.rsplit_once(", at ").expect("an address").1.to_owned();
        }
        assert!(
            Instant::now() < until,
            "the example never listened: {said:?}\n{}",
            fs::read_to_string(log).unwrap_or_default()
        );
        thread::sleep(Duration::from_millis(200));
    }
}

/// What the example's log says as its prompt opens.
const PROMPTED: &str = "the program asks the person whether an agent may drive it";

/// How many prompts the example's log at `log` tells.
fn prompts(log: &Path) -> usize {
    fs::read_to_string(log)
        .unwrap_or_default()
        .matches(PROMPTED)
        .count()
}

/// Waits until the example's log tells a prompt past the `before` first, as the person sees it
/// show, then for the person to read it.
fn prompted(log: &Path, before: usize) {
    let until = Instant::now() + Duration::from_secs(120);
    while prompts(log) <= before {
        assert!(
            Instant::now() < until,
            "no prompt showed: {}",
            fs::read_to_string(log).unwrap_or_default()
        );
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(SEEING);
}

/// The right-hand edge of the window that `session` captures, 200 pixels wide, once the frames that
/// the last act asked are drawn: past the view of the example, which moves, and where the mark
/// shows its buttons to the person.
fn captured(session: &mut Session) -> Vec<Vec<u8>> {
    const EDGE: usize = 200;
    thread::sleep(Duration::from_secs(1));
    let (said, result) = session.tool("capture", json!({}));
    assert_ne!(result["isError"], json!(true), "{said:?}");
    let (width, _, pixels) = image(&result);
    let row = width as usize * 4;
    pixels
        .chunks_exact(row)
        .map(|pixels| pixels[row - EDGE * 4..].to_vec())
        .collect()
}

/// Stops `child`, and waits for its end.
fn stopped(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn main() {
    let server = server();
    let target = server.parent().expect("the target directory");
    let program = target.join(format!(
        "examples/interface{}",
        std::env::consts::EXE_SUFFIX
    ));
    assert!(
        program.is_file(),
        "{} is not built: `cargo build --example interface` first",
        program.display()
    );
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let assets: PathBuf = std::env::args()
        .nth(1)
        .map_or_else(|| workspace.join("target/cooked/examples"), Into::into);
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("slime-mcp-attach");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).expect("the test's folder");
    let (state, log) = (home.join("state"), home.join("interface.log"));
    let running = example(&workspace, &program, &assets, &state, &log);

    // The first agent, allowed this time by the person's keys: Tab to *Allow this time*, which
    // follows *Refuse*, then Enter.
    let (mut first, mut first_server, _) = Session::start(&workspace, "attach-first");
    let address = listed(&mut first, &log);
    let before = prompts(&log);
    let attaching = first.send_tool("attach_program", json!({ "address": address }));
    prompted(&log, before);
    assert!(
        !first.answered(attaching),
        "attached before the person answered"
    );
    keys(&workspace, &["tab", "tab", "enter"]);
    let (said, result) = first.tool_answer(attaching);
    assert_ne!(result["isError"], json!(true), "{said:?}");
    assert!(said[0].contains("attached to interface"), "{said:?}");
    // It drives the example.
    let (said, _) = first.tool(
        "act_on_interface",
        json!({ "action": "press", "element": "main/window/bar/#1" }),
    );
    assert_eq!(said, ["done"]);
    // As the person could, and no more: a command by its name, and what hides the mark, are for
    // the tool that starts a program.
    for (tool, params) in [
        (
            "act_on_interface",
            json!({ "action": "command", "command": "palette.open" }),
        ),
        ("minimize_game", json!({})),
        ("save_game", json!({ "file": home.join("a save") })),
    ] {
        let (said, result) = first.try_tool(tool, params);
        assert_eq!(result["isError"], json!(true), "{tool}: {said:?}");
        assert!(
            said[0].contains("for the tool that started it alone"),
            "{tool}: {said:?}"
        );
    }
    let marked = captured(&mut first);

    // A second agent waits for the person; the first one's `accept` leaves the prompt as it is,
    // and the person refuses the second: refused at once afterwards, for the run.
    let (mut second, mut second_server, _) = Session::start(&workspace, "attach-second");
    let before = prompts(&log);
    let asking = second.send_tool("attach_program", json!({ "address": address }));
    prompted(&log, before);
    let (said, result) = first.try_tool("act_on_interface", json!({ "action": "accept" }));
    assert_eq!(
        result["isError"],
        json!(true),
        "the prompt is the person's: {said:?}"
    );
    assert!(
        !second.answered(asking),
        "the first agent's accept answered the prompt"
    );
    keys(&workspace, &["tab", "enter"]);
    let (said, result) = second.tool_answer(asking);
    assert_eq!(result["isError"], json!(true), "refused: {said:?}");
    assert!(said[0].contains("refused"), "{said:?}");
    let (said, result) = second.try_tool("attach_program", json!({ "address": address }));
    assert_eq!(result["isError"], json!(true), "refused again: {said:?}");
    assert!(said[0].contains("rest of the program's run"), "{said:?}");

    // The first agent detaches, then attaches again, allowed always: a grant, which lets it in
    // without a prompt once the example runs again.
    let (said, _) = first.tool("stop_game", json!({}));
    assert!(said[0].contains("detached"), "{said:?}");
    let before = prompts(&log);
    let attaching = first.send_tool("attach_program", json!({ "address": address }));
    prompted(&log, before);
    keys(&workspace, &["tab", "tab", "tab", "enter"]);
    let (said, result) = first.tool_answer(attaching);
    assert_ne!(result["isError"], json!(true), "{said:?}");
    // The mark now offers *Forget this agent* beside *Detach*: a capture that held it would differ.
    assert!(
        captured(&mut first) == marked,
        "a capture holds the mark that names the agent"
    );
    first.tool("stop_game", json!({}));
    stopped(running);
    let running = example(&workspace, &program, &assets, &state, &log);
    let address = listed(&mut first, &log);
    let (said, result) = first.try_tool("attach_program", json!({ "address": address }));
    assert_ne!(
        result["isError"],
        json!(true),
        "the grant let it in again: {said:?}"
    );

    // The program ends under the agent: the server tells it, and never attaches again by itself,
    // even to the program running again.
    stopped(running);
    let (said, result) = first.try_tool("find_elements", json!({ "role": "Button" }));
    assert_eq!(result["isError"], json!(true), "{said:?}");
    assert!(said[0].contains("attach again"), "{said:?}");
    let running = example(&workspace, &program, &assets, &state, &log);
    listed(&mut first, &log);
    let (said, result) = first.try_tool("find_elements", json!({ "role": "Button" }));
    assert_eq!(
        result["isError"],
        json!(true),
        "not attached again: {said:?}"
    );
    assert!(said[0].contains("no game runs"), "{said:?}");

    stopped(running);
    for server in [&mut first_server, &mut second_server] {
        let _ = server.kill();
        let _ = server.wait();
    }
    println!("attach: allowed, refused, granted, the mark in no capture");
}
