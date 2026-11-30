use crate::{api::Api, config::Config, outbox, request_outbox};
use anyhow::Result;
use std::process::{Command, Stdio};

pub(crate) mod blockage;
mod retry;
mod state;
pub(crate) mod status;
pub(crate) mod worker;

pub struct Scope {
    pub server: String,
    pub tenant: String,
    pub origin: String,
}

impl Scope {
    pub fn new(api: &Api, tenant: &str) -> Self {
        Self {
            server: api.server().to_owned(),
            tenant: tenant.to_owned(),
            origin: outbox::fingerprint(api.server(), tenant, &api.token),
        }
    }

    /// The queued writes of this scope, oldest first.
    pub fn writes(&self) -> Result<Vec<request_outbox::PendingRequest>> {
        Ok(request_outbox::entries()?
            .into_iter()
            .map(|(_, request)| request)
            .filter(|request| {
                request_outbox::delivery::matches(request, &self.server, &self.tenant, &self.origin)
            })
            .collect())
    }

    /// The writes delivery would try now, oldest first: those not set aside after a rejection
    /// and not waiting behind such a write.
    pub fn deliverable_writes(&self) -> Result<Vec<request_outbox::PendingRequest>> {
        let writes = self.writes()?;
        Ok(request_outbox::hold::deliverable(&writes)
            .into_iter()
            .cloned()
            .collect())
    }

    /// What a worker could still deliver: writes in the normal queue and hook events.
    pub fn deliverable(&self) -> Result<usize> {
        Ok(self.deliverable_writes()?.len() + self.pending_hooks()?)
    }

    pub fn pending_writes(&self) -> Result<usize> {
        Ok(self.writes()?.len())
    }

    pub fn pending_hooks(&self) -> Result<usize> {
        if std::env::var("CODE_JOURNAL_HOOK_FLUSH").as_deref() == Ok("off") {
            return Ok(0);
        }
        Ok(outbox::entries()?
            .iter()
            .filter(|(_, event)| event["origin"].as_str() == Some(&self.origin))
            .count())
    }
}

pub fn enabled() -> bool {
    std::env::var("CODE_JOURNAL_AUTO_SYNC").as_deref() != Ok("off")
}

pub fn wake(api: &Api, tenant: &str) -> Result<()> {
    if api.offline() || !enabled() {
        return Ok(());
    }
    let scope = Scope::new(api, tenant);
    if scope.deliverable()? == 0 {
        return Ok(());
    }
    let saved = state::load(&scope)?;
    if saved.blocked
        && saved
            .last_attempt_at
            .is_some_and(|time| crate::request_age::now().saturating_sub(time) < 60)
    {
        return Ok(());
    }
    let Some(lock) = state::try_lock(&scope)? else {
        return Ok(());
    };
    let mut process = Command::new(std::env::current_exe()?);
    process
        .args(["--server", api.server(), "request-sync", &scope.origin])
        .env_remove("CJ_PROJECT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::watches::process::detached(&mut process);
    // The worker takes ownership of the lock; redundant starters exit immediately.
    drop(lock);
    process.spawn()?;
    Ok(())
}

pub fn wake_configured() -> Result<()> {
    if !enabled() || (request_outbox::pending()? == 0 && outbox::pending()? == 0) {
        return Ok(());
    }
    let config = Config::load()?;
    let server = std::env::var("CJ_SERVER_URL").unwrap_or(config.server.clone());
    let api = Api::new(&server, &config.token_for(&server)?)?;
    wake(&api, &config.tenant)
}
