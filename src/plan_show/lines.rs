//! Detail lines of `cj plan show` and `cj doc show` that need more than a field lookup.
use serde_json::Value;

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn ref_label(item: &Value) -> String {
    format!("{}:{}", text(&item["kind"]), text(&item["value"]))
}

/// The references with their count against the server limit, so a host sees a full list before
/// it tries to add one.
pub fn refs(value: &Value) -> String {
    let count = value.as_array().map_or(0, Vec::len);
    if count == 0 {
        return "(none)".to_owned();
    }
    let full = if count >= crate::refs::LIMIT {
        ", full: replace the list with --ref instead of adding"
    } else {
        ""
    };
    format!(
        "{count} of {}{full}: {}",
        crate::refs::LIMIT,
        labels(value, ref_label)
    )
}

/// A comma-separated list, or "(none)" so an empty list is visible.
pub fn labels(value: &Value, label: impl Fn(&Value) -> String) -> String {
    let items: Vec<_> = value.as_array().into_iter().flatten().map(label).collect();
    if items.is_empty() {
        "(none)".to_owned()
    } else {
        items.join(", ")
    }
}

/// Says when the content is not the server's current copy: a cached response, possibly with
/// queued local edits applied on top.
pub fn cache(result: &Value) -> Option<String> {
    if result["cached"] != true {
        return None;
    }
    let saved = result["cached_at"]
        .as_str()
        .map_or(String::new(), |at| format!(" saved at {at}"));
    Some(if result["local_pending"] == true {
        format!(
            "cached:    copy{saved} with queued edits applied that are not synchronized; the server may hold a newer revision"
        )
    } else {
        format!(
            "cached:    copy{saved}, not the server's current revision; it may be outdated. Use --fresh before replacing the body"
        )
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn the_refs_line_counts_against_the_limit_and_flags_a_full_list() {
        assert_eq!(super::refs(&json!([])), "(none)");
        let one = json!([{"kind": "path", "value": "a.rs"}]);
        assert_eq!(super::refs(&one), "1 of 30: path:a.rs");
        let full = json!(
            (0..30)
                .map(|n| json!({"kind": "path", "value": format!("{n}.rs")}))
                .collect::<Vec<_>>()
        );
        assert!(super::refs(&full).starts_with("30 of 30, full: replace the list with --ref"));
    }

    #[test]
    fn cached_content_is_labelled_with_its_age_and_pending_edits() {
        assert_eq!(super::cache(&json!({})), None);
        let cached =
            super::cache(&json!({"cached": true, "cached_at": "2026-11-27T10:00:00Z"})).unwrap();
        assert!(cached.contains("saved at 2026-11-27T10:00:00Z") && cached.contains("--fresh"));
        let pending = super::cache(&json!({"cached": true, "local_pending": true})).unwrap();
        assert!(pending.contains("queued edits applied"));
    }
}
