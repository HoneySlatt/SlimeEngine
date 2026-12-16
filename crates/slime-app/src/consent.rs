//! The person's consent in the engine's host: the prompt that asks whether an agent may drive the
//! program, and the mark that names the agents attached, drawn on the presentation's interface
//! (`docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md`,
//! `docs/adr/0333-m6d9a3a2c2-cut-in-two-grants-hashed-by-blake3-in-kdl-refuse-first-the-persons-actions-the-hosts.md`).

use slime_channel::Listener;
use uwui::agents::consent::{Attached, Consent, Mark, MarkChoice, Prompt};
use uwui::host::TargetId;
use uwui::tree::Ui;

/// What the host shows the person of its channel: one prompt at a time, for the hello that has
/// waited longest, and the mark while an agent is attached.
#[derive(Debug)]
pub(crate) struct Person {
    /// The program's name, as the prompt shows it.
    program: String,
    /// The prompt that shows, with the session of the hello that it asks about.
    prompt: Option<(u64, Prompt)>,
    mark: Mark,
    /// The listener's count of attachments that the mark shows.
    shown: Option<u64>,
}

impl Person {
    /// Shows the person nothing yet, for the program named `program`.
    pub(crate) fn new(program: String) -> Self {
        Self {
            program,
            prompt: None,
            mark: Mark::new(),
            shown: None,
        }
    }

    /// At a frame's start: gives `listener` the person's answers that `ui` took, a press of the
    /// prompt's buttons or the mark's, then shows the prompt for the hello that has waited longest,
    /// or takes it away once its tool left, and the mark of the agents attached. Whether a prompt
    /// opened, for which the host asks for the person's attention.
    pub(crate) fn tend(&mut self, listener: &Listener, ui: &mut Ui) -> bool {
        for action in ui.take_person_actions() {
            let answered = self
                .prompt
                .as_ref()
                .and_then(|(session, prompt)| Some((*session, prompt.answer(&action)?)));
            if let Some((session, consent)) = answered {
                match consent {
                    Consent::Once => listener.allow(session, false),
                    Consent::Always => listener.allow(session, true),
                    _ => listener.refuse(session),
                };
                self.close(ui);
                continue;
            }
            match self.mark.answer(&action) {
                Some(MarkChoice::Detach(session)) => listener.detach(session),
                Some(MarkChoice::Forget(session)) => listener.forget(session),
                _ => false,
            };
        }
        let asked = listener.asked();
        if let Some((session, _)) = &self.prompt
            && asked.as_ref().is_none_or(|agent| agent.session != *session)
        {
            self.close(ui);
        }
        let mut opened = false;
        if self.prompt.is_none()
            && let Some(agent) = asked
        {
            tracing::info!(
                session = agent.session,
                "the program asks the person whether an agent may drive it"
            );
            let prompt = Prompt::open(ui, TargetId::MAIN, &self.program, &agent);
            self.prompt = Some((agent.session, prompt));
            opened = true;
        }
        let attachments = listener.attachments();
        if self.shown != Some(attachments) {
            self.shown = Some(attachments);
            let attached: Vec<Attached> = listener
                .attached()
                .into_iter()
                .map(|attachment| Attached {
                    agent: attachment.agent,
                    granted: attachment.granted,
                })
                .collect();
            self.mark.show(ui, TargetId::MAIN, &attached);
        }
        opened
    }

    /// Takes the prompt away.
    fn close(&mut self, ui: &mut Ui) {
        if let Some((_, prompt)) = self.prompt.take() {
            prompt.close(ui);
        }
    }
}
