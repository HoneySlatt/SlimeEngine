//! What a reply of the engine's families tells an agent.

use std::time::{SystemTime, UNIX_EPOCH};

use rmcp::model::CallToolResult;
use slime_channel::{EditorHistory, Fault, Reply, StepAuthor, StepAuthors};
use uwui_mcp::{failure, fault, image, text};

/// The result that tells `reply`, with `payload`, an image's pixels, after it, which are encoded
/// off the server's one thread.
pub(crate) async fn describe(reply: Reply, payload: Vec<u8>) -> CallToolResult {
    match reply {
        Reply::Done => text("done"),
        Reply::Failed { code, message } => fault(Fault::new(code, message)),
        Reply::State { state } => text(format!(
            "frame {}, game time {}: {} fixed steps run, {:.3} s of game time, at a speed of {}; \
             {:.3} s of real time; frames of {:.2} ms on average, {:.2} ms at the longest, over the \
             last ones; {} entities; {}; {}{}",
            state.frame,
            match (state.paused, state.held) {
                (true, true) => "paused, and held by the game, as while it loads",
                (true, false) => "paused",
                (false, true) => "held by the game, as while it loads",
                (false, false) => "running",
            },
            state.steps,
            state.game_seconds,
            state.speed,
            state.real_seconds,
            state.frame_ms,
            state.longest_frame_ms,
            state.entities,
            if state.views.is_empty() {
                "no view named".to_owned()
            } else {
                let names: Vec<&str> = state.views.iter().map(|view| view.name.as_str()).collect();
                format!("views `{}`", names.join("`, `"))
            },
            if state.reports.is_empty() {
                "no report".to_owned()
            } else {
                format!("reports `{}`", state.reports.join("`, `"))
            },
            state
                .views
                .iter()
                .map(|view| if view.settings.is_empty() {
                    format!("\n\nview `{}`: its settings are not given", view.name)
                } else {
                    format!(
                        "\n\nview `{}`, its settings:\n{}",
                        view.name,
                        view.settings.trim_end()
                    )
                })
                .collect::<String>(),
        )),
        Reply::Entity {
            entity,
            parent,
            components,
        } => {
            let mut said = entity.identity;
            if !entity.name.is_empty() {
                said.push_str(&format!(", named {}", entity.name));
            }
            if !parent.is_empty() {
                said.push_str(&format!(", child of {parent}"));
            }
            for component in components {
                said.push_str(&format!("\n\n[{}]\n{}", component.name, component.value));
            }
            text(said)
        }
        Reply::Report { text: report } => text(report),
        Reply::Picked { entity, found } => text(if !found {
            "nothing is picked there".to_owned()
        } else if entity.identity.is_empty() {
            format!(
                "an entity without a persistent identity, named `{}`",
                entity.name
            )
        } else if entity.name.is_empty() {
            entity.identity
        } else {
            format!("{} ({})", entity.identity, entity.name)
        }),
        Reply::Image { width, height } => image(width, height, payload).await,
        Reply::History { history } => {
            let list = |labels: &[String]| {
                if labels.is_empty() {
                    "none".to_owned()
                } else {
                    format!("`{}`", labels.join("`, `"))
                }
            };
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as u64);
            text(format!(
                "level {}\nsteps done, the oldest first: {}\nsteps undone, the next to redo first: \
                 {}\nselected: {}; steps that the level's file does not hold: {}; entries of a \
                 journal recovered at the start: {}; journal {}",
                history.level,
                steps(&history, &history.done, &history.done_by, "done again", now),
                steps(&history, &history.undone, &history.undone_by, "undone", now),
                list(&history.selection),
                history.unwritten,
                history.recovered,
                history.journal
            ))
        }
        Reply::Operations { operations } => text(
            operations
                .iter()
                .map(|operation| {
                    let parameters = if operation.parameters.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", operation.parameters.join(", "))
                    };
                    format!(
                        "{}{parameters}: {}; changes the {}",
                        operation.name, operation.label, operation.changes
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        Reply::Written { left_out } => text(if left_out.is_empty() {
            "the level is written, whole".to_owned()
        } else {
            format!(
                "the level is written; its file could not hold:\n{}",
                left_out.join("\n")
            )
        }),
        Reply::Played { address, .. } => text(format!(
            "the editor plays a game, which listens at {address}"
        )),
        // Lists are read by their pages, the interface by its family's own replies, each by its
        // tool: none of them reaches here.
        reply @ (Reply::Entities { .. }
        | Reply::Journal { .. }
        | Reply::Logs { .. }
        | Reply::Interface { .. }) => failure(format!(
            "the program answered {reply:?}, which this tool does not read"
        )),
    }
}

/// The steps named `labels` of `history`, each with who made it and when, and who last `moved` it,
/// as `authors` says, `now` in milliseconds since 1970; the names alone from an editor that says no
/// author.
fn steps(
    history: &EditorHistory,
    labels: &[String],
    authors: &[StepAuthors],
    moved: &str,
    now: u64,
) -> String {
    if labels.is_empty() {
        return "none".to_owned();
    }
    let step = |(at, label): (usize, &String)| {
        let mut said = format!("`{label}`");
        if let Some(authors) = authors.get(at) {
            said.push_str(&by(history, &authors.made, now));
            if let Some(author) = &authors.moved {
                said.push_str(&format!(", {moved}{}", by(history, author, now)));
            }
        }
        said
    };
    labels
        .iter()
        .enumerate()
        .map(step)
        .collect::<Vec<_>>()
        .join("; ")
}

/// ` by "claude-code", 12 s ago`: `author`, one of `history`'s, an agent's name escaped, as it may
/// say anything.
fn by(history: &EditorHistory, author: &StepAuthor, now: u64) -> String {
    let agent = author
        .agent
        .and_then(|place| history.agents.get(place as usize));
    let mut said = match (author.author.as_str(), agent) {
        ("person", _) => " by the person".to_owned(),
        ("agent", Some(agent)) => format!(" by the agent {:?}", agent.name),
        _ => " by an unknown author".to_owned(),
    };
    if let Some(at) = author.at {
        let seconds = now.saturating_sub(at) / 1000;
        said.push_str(&match seconds {
            0..60 => format!(", {seconds} s ago"),
            60..3600 => format!(", {} min ago", seconds / 60),
            3600..172_800 => format!(", {} h ago", seconds / 3600),
            _ => format!(", {} days ago", seconds / 86_400),
        });
    }
    said
}

#[cfg(test)]
mod tests {
    use slime_channel::StepAgent;

    use super::*;

    #[test]
    fn a_step_is_told_with_its_author_and_its_age() {
        let now = 1_798_761_600_000;
        let author = |author: &str, agent, ago: Option<u64>| StepAuthor {
            author: author.to_owned(),
            agent,
            at: ago.map(|seconds| now - seconds * 1000),
        };
        let made = |made, moved| StepAuthors { made, moved };
        let history = EditorHistory {
            agents: vec![StepAgent {
                name: "a \"b\"\n".to_owned(),
                version: String::new(),
                client: "slime-mcp".to_owned(),
                client_version: String::new(),
                executable: None,
                session: 1,
            }],
            ..EditorHistory::default()
        };
        let labels: Vec<String> = ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec();
        let authors = [
            made(author("agent", Some(0), Some(59)), None),
            made(
                author("person", None, Some(3599)),
                Some(author("agent", Some(0), Some(0))),
            ),
            made(author("unknown", None, None), None),
            // An agent that the reply does not list, and an age of days.
            made(author("agent", Some(7), Some(172_800)), None),
        ];
        assert_eq!(
            steps(&history, &labels, &authors, "undone", now),
            "`a` by the agent \"a \\\"b\\\"\\n\", 59 s ago; `b` by the person, 59 min ago, undone by \
             the agent \"a \\\"b\\\"\\n\", 0 s ago; `c` by an unknown author; `d` by an unknown \
             author, 2 days ago; `e`"
        );
        assert_eq!(steps(&history, &[], &[], "undone", now), "none");
    }
}
