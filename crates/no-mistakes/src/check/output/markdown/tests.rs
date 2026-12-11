use super::{format_new_baseline_line, format_stale_baseline_line};
use no_mistakes::check_ratchet::{BaselineEntry, BaselineSite};
use std::collections::BTreeSet;

#[test]
fn runner_policy_baseline_sites_and_entries_escape_markdown_and_workflow_commands() {
    let site = BaselineSite {
        diagnostic_file: None,
        kind: "advisory:github-actions-runner-policy".into(),
        file: ".github/workflows/`bad`.yml".into(),
        fingerprint: "0".repeat(32),
        analysis_profiles: BTreeSet::new(),
        line: Some(4),
        exemption: None,
        message: Some("bad [link](https://example.com) ::error\nnext".into()),
    };
    let line = format_new_baseline_line(&site);
    assert!(line.contains("``.github/workflows/`bad`.yml``:4"));
    assert!(line.contains(r"\[link\]\(https\://example\.com\)"));
    assert!(
        line.contains(r"\u{3a}:\u{3a}")
            || line.contains(r"\u{3a}\:error")
            || line.contains(r"\u{3a}")
    );
    assert!(!line.contains('\n'));

    let entry = BaselineEntry {
        kind: "advisory:github-actions-runner-policy".into(),
        file: ".github/workflows/`stale`.yml".into(),
        fingerprint: "0".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    let stale_line = format_stale_baseline_line(&entry);
    assert!(stale_line.contains("``.github/workflows/`stale`.yml`` (1)"));
}
