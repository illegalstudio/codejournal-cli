use crate::{
    api::Api,
    config::Config,
    project_folder::{self, Scope},
    session_state::SessionState,
};
use std::time::Duration;

pub fn prepare(state: &mut SessionState, event: &str) {
    if event != "SessionStart" && state.journal_active.is_some() {
        return;
    }
    if let Ok(slug) = std::env::var("CJ_PROJECT") {
        state.project = Some(slug);
        state.journal_active = Some(true);
        return;
    }
    if state.root.is_some() {
        // Without an answer (offline or signed out) events stay queued; delivery discards
        // those of a checkout that turns out to have no project.
        state.inactive = match crate::project_activation::for_hooks() {
            crate::project_activation::Activation::New => Some("new".to_owned()),
            crate::project_activation::Activation::Declined => Some("declined".to_owned()),
            _ => None,
        };
        state.journal_active = Some(state.inactive.is_none());
        return;
    }
    let scope = (|| {
        let config = Config::load().ok()?;
        let api = Api::with_timeout(
            &config.server,
            &config.token().ok()?,
            Duration::from_secs(3),
        )
        .ok()?;
        Some(project_folder::registered(&api, &config.tenant))
    })()
    .unwrap_or(Scope::Unknown);
    match scope {
        Scope::Named(slug) => {
            state.project = Some(slug);
            state.journal_active = Some(true);
        }
        Scope::Outside => {
            state.project = None;
            state.journal_active = Some(false);
        }
        _ => {
            state.journal_active = None;
        }
    }
}
