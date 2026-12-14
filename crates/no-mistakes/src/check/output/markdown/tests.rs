use super::{format_new_baseline_line, format_rule, format_stale_baseline_line, RuleFinding};
use no_mistakes::check_ratchet::{BaselineEntry, BaselineSite};
use std::collections::BTreeSet;

#[test]
fn ordinary_rule_and_new_baseline_messages_render_as_literal_markdown() {
    let message = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/check/markdown-rule-message.txt"
    ))
    .trim_end();
    let finding = RuleFinding {
        rule: "postgres-table-shape".into(),
        file: "schema.sql".into(),
        line: 2,
        message: message.into(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let site = BaselineSite {
        diagnostic_file: None,
        kind: format!("advisory:{}", finding.rule),
        file: finding.file.clone(),
        fingerprint: "0".repeat(32),
        legacy_fingerprints: Vec::new(),
        analysis_profiles: BTreeSet::new(),
        line: Some(finding.line),
        exemption: None,
        message: Some(finding.message.clone()),
    };
    let literal = r"\[settings\]\(https\://example\.test/settings\)";
    assert!(format_rule(&finding).ends_with(literal));
    assert!(format_new_baseline_line(&site).ends_with(literal));
}

#[test]
fn runner_policy_baseline_sites_and_entries_escape_markdown_and_workflow_commands() {
    let site = BaselineSite {
        diagnostic_file: None,
        kind: "advisory:github-actions-runner-policy".into(),
        file: ".github/workflows/`bad`.yml".into(),
        fingerprint: "0".repeat(32),
        legacy_fingerprints: Vec::new(),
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

    let growth = no_mistakes::check_ratchet::BaselineGrowth {
        kind: "advisory:github-actions-runner-policy".into(),
        previous: 1,
        current: 3,
        added: 2,
        files: std::collections::BTreeMap::from([(".github/workflows/`new`.yml".into(), 2)]),
    };
    let growth_line = super::format_growth_baseline_line(&growth);
    assert!(growth_line.contains("`advisory:github-actions-runner-policy` +2 (1 -> 3:"));
    assert!(growth_line.contains("``.github/workflows/`new`.yml`` +2"));
}

#[test]
fn ordinary_backtick_paths_and_generic_stale_baseline_entries_escape_safely() {
    let finding = RuleFinding {
        rule: "postgres-table-shape".into(),
        file: "src/`odd`/schema.sql".into(),
        line: 3,
        message: "table comment missing".into(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    assert_eq!(
        format_rule(&finding),
        "- ``src/`odd`/schema.sql``:3 postgres-table-shape table comment missing"
    );

    let generic_stale = BaselineEntry {
        kind: "unanalyzable".into(),
        file: "src/a\n##vso[task.logissue]b.sql".into(),
        fingerprint: "0".repeat(32),
        count: 2,
        analysis_profiles: BTreeSet::new(),
    };
    assert_eq!(
        format_stale_baseline_line(&generic_stale),
        r"Stale unanalyzable in src/a\n\u{23}#vso[task.logissue]b.sql (2); prune with no-mistakes check --write-baseline"
    );
}
