use super::{check, fixture};
use serde_json::json;
use std::fs;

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
fn ddl_only_refresh_preserves_unchecked_routine_body_allowance() {
    let root = super::super::saved_fixture::materialize_path(&fixture("native-rule-scopes"));
    let baseline = root.path().join("empty-baseline.json");
    fs::remove_file(&baseline).unwrap();

    let (status, initialized) = check(
        root.path(),
        &["--config", "trigger.yml", "--write-baseline"],
    );
    assert_eq!(status, 0, "{initialized}");
    let sites = initialized["baselineRatchet"]["baselined"]
        .as_array()
        .unwrap();
    assert_eq!(sites.len(), 1, "{initialized}");
    assert_eq!(sites[0]["file"], "body/dynamic.sql", "{initialized}");
    let saved = fs::read(&baseline).unwrap();

    let (status, ddl) = check(root.path(), &["--config", "ddl.yml"]);
    assert_eq!(status, 0, "{ddl}");
    assert_eq!(ddl["baselineRatchet"]["stale"], json!([]), "{ddl}");
    let (status, refreshed) = check(root.path(), &["--config", "ddl.yml", "--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");
    assert_eq!(fs::read(&baseline).unwrap(), saved);

    let (status, full) = check(root.path(), &["--config", "trigger.yml"]);
    assert_eq!(status, 0, "{full}");
    assert_eq!(full["baselineRatchet"]["baselined"], json!(sites));

    fs::remove_file(root.path().join("body/dynamic.sql")).unwrap();
    let (status, removed) = check(root.path(), &["--config", "trigger.yml"]);
    assert_eq!(status, 1, "{removed}");
    let stale = removed["baselineRatchet"]["stale"].as_array().unwrap();
    assert_eq!(stale.len(), 1, "{removed}");
    assert_eq!(
        stale[0]["fingerprint"], sites[0]["fingerprint"],
        "{removed}"
    );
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
    let root = fixture("native-rule-scopes");
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_row_lock_proofs",
        &[
            ("ratchet", root.clone(), root.join("row-proof.yml")),
            ("legacy", root.clone(), root.join("row-proof-legacy.yml")),
        ],
        &[],
        &[],
    );
    for (name, expected) in [
        ("ratchet", &[4, 9, 14, 19][..]),
        ("legacy", &[4, 9, 14, 19, 20, 25][..]),
    ] {
        let result = &reports[name];
        assert_eq!(result["exitCode"], 1, "{result}");
        let mut lines: Vec<_> = result["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| {
                assert_eq!(finding["rule"], "postgres-lock-written-rows-only");
                assert_eq!(finding["target"], "unanalyzable");
                finding["line"].as_u64().unwrap()
            })
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{result}");
    }
    let report = &reports["ratchet"]["report"];
    for (bucket, line) in [("exempted", 20), ("new", 25)] {
        let sites = report["baselineRatchet"][bucket].as_array().unwrap();
        assert_eq!(sites.len(), 1, "{report}");
        assert_eq!(sites[0]["kind"], "unanalyzable", "{report}");
        assert_eq!(sites[0]["file"], "src/query.ts", "{report}");
        assert_eq!(sites[0]["line"], line, "{report}");
    }
}
