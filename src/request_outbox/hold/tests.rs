use super::*;
use serde_json::{Value, json};

const DOC: &str = "d35ca5f6-0000-4000-8000-000000000001";
const PLAN: &str = "aaaaaaaa-0000-4000-8000-000000000002";

fn write(method: &str, path: &str, body: Value) -> PendingRequest {
    let mut request = crate::request_outbox::new(
        "https://example.test",
        method,
        &format!("/api/v1/tenants/personal/{path}"),
        Some(body),
    );
    request.created_at = Some(1);
    request
}

fn aside(mut request: PendingRequest) -> PendingRequest {
    request.set_aside = Some(SetAside {
        at: 1,
        error: "API returned 422".to_owned(),
    });
    request
}

fn kept(writes: &[PendingRequest]) -> Vec<&str> {
    deliverable(writes)
        .into_iter()
        .map(|request| request.path.trim_start_matches("/api/v1/tenants/personal/"))
        .collect()
}

#[test]
fn independent_writes_pass_a_rejected_doc_edit_while_edits_of_that_doc_wait() {
    let writes = [
        aside(write(
            "PATCH",
            &format!("docs/{DOC}"),
            json!({"add_refs": []}),
        )),
        write("POST", "projects/demo/entries", json!({"title": "Later"})),
        write("PATCH", "docs/d35ca5f6", json!({"body": "Short prefix"})),
        write("POST", "projects/demo/checkout-activity", json!({})),
    ];
    assert_eq!(
        kept(&writes),
        ["projects/demo/entries", "projects/demo/checkout-activity"]
    );
}

#[test]
fn a_rejected_creation_holds_the_writes_that_use_its_reserved_id_and_their_followers() {
    let writes = [
        aside(write(
            "POST",
            "projects/demo/plans",
            json!({"id": PLAN, "title": "Plan"}),
        )),
        write(
            "POST",
            &format!("plans/{PLAN}/steps"),
            json!({"text": "Step"}),
        ),
        write("PATCH", &format!("plans/{PLAN}"), json!({"body": "Edit"})),
        write("POST", "projects/demo/logs", json!({"title": "Unrelated"})),
    ];
    assert_eq!(kept(&writes), ["projects/demo/logs"]);
}

#[test]
fn a_rejected_project_registration_holds_its_project_and_a_rejected_entry_holds_nothing() {
    let registration = [
        aside(write("POST", "projects", json!({"slug": "demo"}))),
        write("POST", "projects/demo/entries", json!({})),
        write("POST", "projects/other/entries", json!({})),
    ];
    assert_eq!(kept(&registration), ["projects/other/entries"]);
    let entry = [
        aside(write("POST", "projects/demo/entries", json!({}))),
        write("POST", "projects/demo/entries", json!({})),
        write("PUT", "projects/demo/rules", json!({})),
    ];
    assert_eq!(
        kept(&entry),
        ["projects/demo/entries", "projects/demo/rules"]
    );
    let rules = [
        aside(write("PUT", "projects/demo/rules", json!({}))),
        write("PUT", "projects/demo/rules", json!({})),
        write("POST", "projects/demo/entries", json!({})),
    ];
    assert_eq!(kept(&rules), ["projects/demo/entries"]);
}

#[test]
fn record_identifiers_match_by_hex_prefix_but_names_match_exactly() {
    assert!(same("t/docs/d35ca5f6", &format!("t/docs/{DOC}")));
    assert!(!same("t/docs/d35ca5f6", "t/tasks/d35ca5f6"));
    assert!(!same("t/projects/demo", "t/projects/demo-two"));
    assert!(!same("t/plans/3", "t/plans/34"));
}
