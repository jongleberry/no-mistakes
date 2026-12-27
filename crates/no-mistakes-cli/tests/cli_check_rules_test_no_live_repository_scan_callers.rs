use super::{PathBuf, RULE};

#[test]
fn reports_one_caller_per_scan_across_runner_projects() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/thistle-runtime-callers")
        .canonicalize()
        .unwrap();
    let result = crate::check_json_snapshot::assert_saved_fixture_report(
        "thistle_runtime_callers",
        &[("projects", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--only", RULE],
    );
    let rows = result["projects"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 1, "{result}");
    assert_eq!(rows[0]["file"], "job.ts");
    assert_eq!(rows[0]["line"], 2);
    assert!(rows[0]["message"]
        .as_str()
        .unwrap()
        .contains("worker.test.ts:4"));
}
