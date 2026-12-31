// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, run, selected_files, stdout, Value};

#[test]
fn literal_embeds_are_resources_and_computed_readers_stay_in_cargo() {
    let root = cargo_workspace_fixture().with_file_name("rust-embeds");
    let query = |command: &str, extra: &[&str]| -> Value {
        let mut args = vec![
            command,
            "src/read.sql",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ];
        args.extend_from_slice(extra);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_str(&stdout(&output)).unwrap()
    };
    for extra in [&[][..], &["--relationship", "resource"]] {
        let report = query("dependents", extra);
        let files = report["files"].as_array().unwrap();
        let paths: Vec<_> = files.iter().map(|f| f["path"].as_str().unwrap()).collect();
        assert_eq!(paths, ["src/lib.rs", "tests/bytes.rs", "tests/manifest.rs"]);
        for file in files {
            assert_eq!(file["depth"], 1);
            assert!(file["via"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "resource"));
        }
    }
    // The importers command is scoped to TS/JS module loads.
    assert_eq!(
        query("importers", &[])["directImporters"],
        serde_json::json!([])
    );
    let expected = [
        "src/lib.rs",
        "tests/bytes.rs",
        "tests/computed.rs",
        "tests/manifest.rs",
    ];
    let plan = plan_cargo_in(&root, &["--changed-file", "src/read.sql"]);
    assert_eq!(selected_files(&plan), expected);
    assert_eq!(plan["fallback_triggered"], true);
    let impact = query("impacted-checks", &[]);
    let checks: Vec<_> = impact["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["files"][0].as_str().unwrap())
        .collect();
    assert_eq!(checks, expected);
}
