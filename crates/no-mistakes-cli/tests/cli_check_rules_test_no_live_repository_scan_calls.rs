use super::{PathBuf, RULE};

#[test]
fn follows_only_called_workspace_exports_at_the_runner_entry() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/thistle-runtime-calls")
        .canonicalize()
        .unwrap();
    let cases = [
        ".no-mistakes",
        "mocked",
        "mixed",
        "alias",
        "uncalled",
        "quiet",
        "barrel",
        "scanner",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let results = crate::check_json_snapshot::assert_saved_fixture_report(
        "thistle_runtime_calls",
        &cases,
        &[],
        &["--only", RULE],
    );
    let rows = results[".no-mistakes"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 1, "{results}");
    assert_eq!(rows[0]["file"], "packages/sprig/index.js");
    assert_eq!(rows[0]["line"], 2);
    for (case, file, line) in [
        ("scanner", "packages/sprig/index.js", 4),
        ("barrel", "sweep.ts", 2),
    ] {
        let rows = results[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{results}");
        assert_eq!(rows[0]["file"], file);
        assert_eq!(rows[0]["line"], line);
    }
    for case in ["mocked", "mixed", "alias", "uncalled", "quiet"] {
        assert_eq!(results[case]["exitCode"], 0, "{results}");
    }
}
