use super::{check, fixture};
use serde_json::json;

#[test]
fn native_rule_scopes_cover_standalone_conflict_ordering_once() {
    let (status, report) = check(
        &fixture("native-rule-scopes"),
        &["--config", "conflict.yml"],
    );
    assert_eq!(status, 1, "{report}");
    assert_eq!(report["rules"], json!([]), "{report}");
    let sites = report["baselineRatchet"]["new"].as_array().unwrap();
    assert_eq!(sites.len(), 1, "{report}");
    assert_eq!(sites[0]["kind"], "unanalyzable", "{report}");
    assert_eq!(sites[0]["file"], "queries/malformed.sql", "{report}");
}

#[test]
fn native_rule_scopes_respect_basename_matches_and_offset_excludes() {
    let (status, report) = check(
        &fixture("native-rule-scopes"),
        &["--config", "selection.yml"],
    );
    assert_eq!(status, 1, "{report}");
    let sites = report["baselineRatchet"]["new"].as_array().unwrap();
    let files: Vec<_> = sites
        .iter()
        .map(|site| site["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        ["offset/selected.sql", "other/name-only.sql"],
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");
}

#[test]
fn native_rule_scopes_preserve_trigger_projections_alongside_disjoint_sql_rules() {
    let root = fixture("native-rule-scopes");
    let (status, report) = check(&root, &["--config", "trigger.yml"]);
    assert_eq!(status, 1, "{report}");
    let sites = report["baselineRatchet"]["new"].as_array().unwrap();
    assert_eq!(sites.len(), 1, "{report}");
    assert_eq!(sites[0]["kind"], "unanalyzable", "{report}");
    assert_eq!(sites[0]["file"], "body/dynamic.sql", "{report}");

    let (status, report) = check(&root, &["--config", "ddl.yml"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["new"], json!([]), "{report}");
}

#[test]
fn native_rule_scopes_use_relative_paths_for_generated_column_writes() {
    let (status, report) = check(
        &fixture("native-rule-scopes"),
        &["--config", "generated.yml"],
    );
    assert_eq!(status, 1, "{report}");
    let sites = report["baselineRatchet"]["new"].as_array().unwrap();
    let files: Vec<_> = sites
        .iter()
        .map(|site| site["file"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["other/schema.sql", "root-write.sql"], "{report}");
}

#[test]
fn baseline_ratchet_preserves_unresolved_row_proofs() {
    let (status, report) = check(
        &fixture("native-rule-scopes"),
        &["--config", "row-proof.yml"],
    );
    assert_eq!(status, 1, "{report}");
    let findings = report["rules"].as_array().unwrap();
    let lines: Vec<_> = findings
        .iter()
        .filter_map(|finding| {
            (finding["rule"] == "postgres-lock-written-rows-only"
                && finding["target"] == "unanalyzable")
                .then(|| finding["line"].as_u64().unwrap())
        })
        .collect();
    assert_eq!(lines, [4, 9], "{report}");
}
