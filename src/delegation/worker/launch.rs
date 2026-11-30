use super::super::{args, lifecycle, process, reads, store, text};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    fs::OpenOptions,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub fn launch(id: &str, recover: bool) -> Result<Value> {
    launch_attempt(id, recover, None)
}

pub fn launch_with_timeout(id: &str, timeout: Option<f64>) -> Result<Value> {
    launch_attempt(id, true, timeout)
}

fn launch_attempt(id: &str, recover: bool, timeout: Option<f64>) -> Result<Value> {
    let session = lifecycle::prepare(id, recover, timeout)?;
    let log = store::directory()?.join(format!("{id}-supervisor.log"));
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let output = options.open(log)?;
    let mut command = Command::new(std::env::current_exe()?);
    let captured: Value = serde_json::from_str(text(&session, "journal_context"))?;
    if captured["offline"] == true {
        command.arg("--offline").env("CJ_DELEGATION_OFFLINE", "1");
    }
    command
        .args(["delegation", "_worker", id])
        .env("CJ_DELEGATION_ID", id)
        .env("CJ_DELEGATION_ROLE", "guest")
        .env("CJ_DELEGATION_TOKEN", text(&session, "attempt_token"))
        .env("CJ_DELEGATION_ATTEMPT", session["attempt"].to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(output);
    crate::watches::process::detached(&mut command);
    let child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            store::transaction(|db| {
                store::update(
                    db,
                    id,
                    json!({"status":"stalled","error":format!("cannot launch supervisor: {error}"),"updated_at":super::super::now()}),
                )
            })?;
            return Err(error.into());
        }
    };
    let pid = child.id();
    store::transaction(|db| {
        let current = store::get(db, id)?;
        if current["attempt_token"] == session["attempt_token"]
            && matches!(text(&current, "status"), "starting" | "recovering")
        {
            store::update(
                db,
                id,
                json!({"supervisor_pid":pid,"supervisor_identity":process::identity(pid)}),
            )?;
        }
        Ok(())
    })?;
    std::thread::spawn(move || {
        let mut child = child;
        let _ = child.wait();
    });
    let started = Instant::now();
    loop {
        let current = store::get(&store::open()?, id)?;
        if current["guest_pid"].is_number()
            || super::super::terminal(&current)
            || text(&current, "status") == "stalled"
        {
            let read = args::ReadArgs {
                context: args::ContextArgs {
                    id: id.to_owned(),
                    role: None,
                },
                after: None,
                events_only: false,
                full: false,
            };
            return reads::snapshot(&read, false);
        }
        ensure!(
            still_starting(
                started.elapsed(),
                process::alive(&json!(pid)),
                text(&current, "status")
            ),
            "delegation {id} startup was not confirmed; inspect cj delegation status {id}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Whether to keep waiting for the guest. Preparing a sandbox can take longer than the first
/// five seconds, so the wait goes on while the supervisor this launch started is alive and still
/// starting the guest, instead of reporting a failure for a delegation that is about to run.
fn still_starting(elapsed: Duration, supervisor_alive: bool, status: &str) -> bool {
    elapsed < Duration::from_secs(5)
        || (elapsed < Duration::from_secs(60)
            && supervisor_alive
            && matches!(status, "starting" | "recovering"))
}

#[cfg(test)]
mod tests {
    use super::still_starting;
    use std::time::Duration;

    #[test]
    fn a_live_supervisor_that_is_still_starting_gets_more_time_than_a_dead_one() {
        let seconds = Duration::from_secs;
        assert!(still_starting(seconds(2), false, "starting"));
        assert!(still_starting(seconds(12), true, "starting"));
        assert!(still_starting(seconds(12), true, "recovering"));
        assert!(!still_starting(seconds(12), false, "starting"));
        assert!(!still_starting(seconds(12), true, "waiting_for_host"));
        assert!(!still_starting(seconds(61), true, "starting"));
    }
}
