use super::{run, Path};

fn check(config: &str) -> serde_json::Value {
    report_for("skipped-sql-sources", config)
}

fn report_for(fixture: &str, config: &str) -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check")
        .join(fixture);
    let output = run(
        env!("CARGO_BIN_EXE_no-mistakes"),
        &root,
        &[
            "check",
            "--config",
            config,
            "--format",
            "json",
            "--profile",
            "ci",
        ],
    );
    let expected = i32::from(!matches!(config, ".no-mistakes.yml" | "allow.yml"));
    assert_eq!(output.status.code(), Some(expected), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn skipped_sql_sources_preserve_independent_findings() {
    let control = check("control.yml");
    let listed = check("listed.yml");
    let size = check("size.yml");
    for report in [&listed, &size] {
        assert_eq!(report["rules"], control["rules"]);
        assert!(report["incomplete"].as_array().is_none_or(Vec::is_empty));
    }
    assert!(listed["warnings"].as_array().is_none_or(Vec::is_empty));
    assert_eq!(size["warnings"].as_array().unwrap().len(), 1);
    insta::assert_snapshot!(format!("{}\n{}", listed["rules"], size["warnings"]));
}

#[test]
fn skipped_sql_sources_still_block_dependent_queries() {
    let report = check("needed.yml");
    let gap = &report["incomplete"][0];
    assert_eq!(gap["consumer"], "postgres-require-query-annotation");
    assert!(gap["file"].as_str().unwrap().ends_with("paint.ts"));
}

fn inventory_report(config: &str) -> serde_json::Value {
    report_for("skipped-lock-sites", config)
}

#[test]
fn skipped_sql_sources_do_not_remove_baselined_locks() {
    let control = inventory_report(".no-mistakes.yml");
    assert_eq!(control["rules"], serde_json::json!([]), "{control}");
    let report = inventory_report("skipped.yml");
    let rules = report["rules"].as_array().unwrap();
    assert!(
        !rules.iter().any(|row| row["target"] == "stale-baseline"),
        "{report}"
    );
    assert!(
        rules.iter().any(|row| row["file"] == "claim.ts"
            && row["target"] == "unanalyzable"
            && row["message"]
                .as_str()
                .unwrap()
                .contains("TypeScript source could not be analyzed")),
        "{report}"
    );
    insta::assert_snapshot!(report["rules"].to_string());
}

#[test]
fn skipped_sql_sources_only_hide_unproven_executor_names() {
    let report = inventory_report("names.yml");
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "{report}");
    assert!(rules.iter().any(|row| row["target"] == "offset"));
    assert!(rules
        .iter()
        .any(|row| row["message"].as_str().unwrap().contains("typo")));
    insta::assert_snapshot!(report["rules"].to_string());
}

#[test]
fn skipped_sql_sources_do_not_prove_counts_or_unused_allowances() {
    let counts = inventory_report("counts.yml");
    assert!(
        !counts["incomplete"].as_array().unwrap().is_empty(),
        "{counts}"
    );
    let allow = inventory_report("allow.yml");
    assert!(
        allow["incomplete"].as_array().is_none_or(Vec::is_empty),
        "{allow}"
    );
    for report in [counts, allow] {
        assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    }
}

#[test]
fn skipped_sql_sources_preserve_findings_with_allow_entries() {
    let listed = report_for("skipped-allow", "listed.yml");
    let size = report_for("skipped-allow", "size.yml");
    for report in [&listed, &size] {
        assert!(
            report["incomplete"].as_array().is_none_or(Vec::is_empty),
            "{report}"
        );
        let rules = report["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 2, "{report}");
        assert!(rules.iter().all(|rule| rule["file"] == "readable.ts"));
    }
    assert_eq!(listed["rules"], size["rules"]);
    insta::assert_snapshot!(listed["rules"].to_string());
}

#[test]
fn skipped_sql_sources_do_not_prove_an_exclusion_unused() {
    let report = inventory_report("exclusions.yml");
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{report}");
    assert!(
        warnings[0].as_str().unwrap().contains("misspelled"),
        "{report}"
    );
}
