use super::{bin, git_init, json, plan, saved_fixture, selected_files};
use std::process::Command;

#[test]
fn sql_objects_warn_only_when_unaccounted() {
    let fixture = saved_fixture::materialize("test-plan", "sql-object-inputs");
    let root = fixture.path();
    git_init(root);
    std::fs::remove_file(root.join("db/removed.sql")).unwrap();
    let expected = [
        "db/available.sql",
        "db/totals.sql",
        "db/one.sql",
        "db/audit.sql",
        "db/color.sql",
        "db/items.sql",
        "db/incomplete.sql",
        "db/removed.sql",
    ];
    let args = expected
        .iter()
        .copied()
        .chain(["db/list.sql", "db/seed.sql"])
        .flat_map(|file| ["--changed-file", file])
        .chain(["--base", "HEAD", "--json"])
        .collect::<Vec<_>>();
    let report = json(&plan(root, "bun", &args));
    assert_eq!(report["fallback_triggered"], false);
    assert!(selected_files(&report).is_empty());
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), expected.len(), "{warnings:?}");
    for file in expected {
        assert!(
            warnings.iter().any(|w| {
                let message = w["message"].as_str().unwrap();
                w["type"] == "unaccounted-change"
                    && w["file"] == file
                    && message.contains(file)
                    && message.contains("testPlan.bun.fullSuiteTriggers")
            }),
            "{file}: {warnings:?}"
        );
    }
    let deleted = json(&plan(
        root,
        "bun",
        &["--changed-file", "db/removed.sql", "--json"],
    ));
    assert!(
        deleted["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["type"] == "unaccounted-change" && warning["file"] == "db/removed.sql"
            }),
        "{deleted}"
    );
    for file in ["db/owned.sql", "db/imported.sql", "db/read.sql"] {
        let covered = json(&plan(root, "bun", &["--changed-file", file, "--json"]));
        assert_eq!(selected_files(&covered), ["items.test.ts"], "{covered}");
        assert_eq!(covered["warnings"], serde_json::json!([]), "{covered}");
    }
}

#[test]
fn sql_objects_reach_impacted_checks_and_text_diagnostics() {
    let fixture = saved_fixture::materialize("test-plan", "sql-object-inputs");
    let root = fixture.path();
    let file = "db/available.sql";
    let impacted = |format| {
        Command::new(bin())
            .args(["impacted-checks", file, "--root"])
            .arg(root)
            .args(["--format", format])
            .output()
            .unwrap()
    };
    let report = json(&impacted("json"));
    assert_eq!(
        report["warnings"][0]["type"], "unaccounted-change",
        "{report}"
    );
    assert_eq!(report["warnings"][0]["file"], file);
    for output in [
        plan(root, "bun", &["--changed-file", file, "--format", "paths"]),
        impacted("paths"),
    ] {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}");
        assert!(
            stderr.contains(file) && stderr.contains("testPlan.bun.fullSuiteTriggers"),
            "{stderr}"
        );
    }
}
