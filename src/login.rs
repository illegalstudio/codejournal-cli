use crate::api::public_client;
use crate::api_status;
use crate::config::Config;
use anyhow::{Context, Result, bail};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct DeviceRequest {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: u64,
}

pub fn run(explicit_server: Option<&str>) -> Result<()> {
    let server = explicit_server
        .map(str::to_owned)
        .or_else(|| Config::load().ok().map(|config| config.server))
        .unwrap_or_else(|| "https://codejournal.online".to_owned());
    let server = server.trim_end_matches('/').to_owned();
    let client = public_client(&server)?;
    let response = client
        .post(format!("{server}/api/v1/device/requests"))
        .header("Accept", "application/json")
        .send()?;
    let request: DeviceRequest = serde_json::from_value(payload(response)?)?;
    // The page asks the user to type the code: a code carried in a link is how device-code phishing works.
    crate::stdout::println!(
        "{}",
        login_instructions(&request.verification_uri, &request.user_code)
    );
    let _ = webbrowser::open(&request.verification_uri);
    let deadline = Instant::now() + Duration::from_secs(request.expires_in);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_secs(request.interval.max(5)));
        let response = client
            .post(format!("{server}/api/v1/device/token"))
            .header("Accept", "application/json")
            .json(&json!({ "device_code": request.device_code }))
            .send()?;
        if response.status() == StatusCode::PRECONDITION_REQUIRED {
            continue;
        }
        let token_response = payload(response)?;
        let token = token_response["access_token"]
            .as_str()
            .context("missing access token")?;
        let response = client
            .get(format!("{server}/api/v1/me"))
            .bearer_auth(token)
            .header("Accept", "application/json")
            .send()?;
        let profile = payload(response)?;
        let tenant = profile["tenant"]["slug"]
            .as_str()
            .context("missing tenant")?;
        Config::store(server, tenant.to_owned(), token.to_owned())?;
        crate::stdout::println!("Logged in to workspace {tenant}.");
        return Ok(());
    }
    bail!("device code expired; run cj login again")
}

/// A link clicked inside another app (an agent's chat, for example) can open a sandboxed tab
/// where the page cannot sign in, so the address is to be typed or pasted into a new tab.
fn login_instructions(verification_uri: &str, user_code: &str) -> String {
    format!(
        "Open {verification_uri} in a new browser tab.\n\
         Type or paste the address: a link clicked inside another app can open a tab that cannot sign in.\n\
         Then type this code: {}",
        display_code(user_code)
    )
}

/// Groups the code in blocks of four, which the approval page also accepts.
fn display_code(code: &str) -> String {
    code.as_bytes()
        .chunks(4)
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join("-")
}

fn payload(response: reqwest::blocking::Response) -> Result<Value> {
    let status = response.status();
    let value = response.json().unwrap_or(Value::Null);
    checked_payload(status, value)
}

fn checked_payload(status: StatusCode, value: Value) -> Result<Value> {
    if !status.is_success() {
        return Err(api_status::error(status, &crate::api::sanitized(value)));
    }
    if value.is_null() {
        bail!("API returned invalid JSON during login");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_printed_code_is_grouped_for_typing() {
        assert_eq!(display_code("ABCDEF123456"), "ABCD-EF12-3456");
    }

    #[test]
    fn login_instructions_ask_for_a_new_tab_and_carry_no_code_in_the_address() {
        let text = login_instructions("https://codejournal.online/device", "ABCDEF123456");
        assert!(text.starts_with("Open https://codejournal.online/device in a new browser tab.\n"));
        assert!(text.contains("Type or paste the address"));
        assert!(text.ends_with("Then type this code: ABCD-EF12-3456"));
        assert!(!text.contains("?code="));
    }

    #[test]
    fn credentials_are_preserved_but_errors_are_redacted_and_actionable() {
        let token = format!("ghp_{}", "a".repeat(36));
        let body = json!({"access_token": token});
        assert_eq!(checked_payload(StatusCode::OK, body.clone()).unwrap(), body);
        let error = checked_payload(
            StatusCode::UPGRADE_REQUIRED,
            json!({
                "message": format!("Update required {token}"), "minimum_version": "1.0.0",
            }),
        )
        .unwrap_err()
        .to_string();
        assert!(!error.contains(&token));
        assert!(error.contains("cj update"));
    }
}
