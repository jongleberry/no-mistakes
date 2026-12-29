use super::{run, Path};

fn check(config: &str) -> serde_json::Value {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/skipped-sql-sources");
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
    assert_eq!(output.status.code(), Some(1), "{output:?}");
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
