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
                warning["type"] == "unaccounted-change"
                    && warning["file"] == "db/removed.sql"
                    && warning["message"]
                        .as_str()
                        .unwrap()
                        .contains("SQL file with unavailable contents")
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

#[test]
fn sql_diff_stdin_distinguishes_queries_and_seeds_from_definitions() {
    let fixture = saved_fixture::materialize("test-plan", "sql-object-inputs");
    let root = fixture.path();
    std::fs::copy(root.join("db/list.sql"), root.join("db/available.sql")).unwrap();
    let report = json(
        &Command::new(bin())
            .args(["tests", "plan", "bun", "--root"])
            .arg(root)
            .args(["--diff-stdin", "--json"])
            .stdin(std::fs::File::open(root.join("changes.diff")).unwrap())
            .output()
            .unwrap(),
    );
    let warnings = report["warnings"].as_array().unwrap();
    let files = warnings
        .iter()
        .filter(|w| w["type"] == "unaccounted-change")
        .map(|w| w["file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(files, ["db/available.sql", "db/new.sql"], "{report}");
    assert!(
        warnings.iter().all(|w| w["message"]
            .as_str()
            .unwrap()
            .contains("SQL object definition")),
        "{report}"
    );
    assert_eq!(report["fallback_triggered"], false);
}

#[test]
fn sql_base_warns_when_a_query_replaces_the_only_view() {
    let fixture = saved_fixture::materialize("test-plan", "sql-object-inputs");
    let root = fixture.path();
    git_init(root);
    let file = "db/available.sql";
    std::fs::copy(root.join("db/list.sql"), root.join(file)).unwrap();
    let report = json(&plan(
        root,
        "bun",
        &["--changed-file", file, "--base", "HEAD", "--json"],
    ));
    assert_eq!(
        report["warnings"][0]["type"], "unaccounted-change",
        "{report}"
    );
    assert_eq!(report["warnings"][0]["file"], file);
    assert_eq!(report["fallback_triggered"], false);
}

fn rename_report(diff: &str) -> serde_json::Value {
    let fixture = saved_fixture::materialize("test-plan", "sql-renames");
    let root = fixture.path();
    let mut command = Command::new(bin());
    command
        .args(["tests", "plan", "bun", "--json", "--root"])
        .arg(root);
    let path = root.join(diff);
    if diff == "edited.diff" {
        command.arg("--diff").arg(path);
    } else {
        command
            .arg("--diff-stdin")
            .stdin(std::fs::File::open(path).unwrap());
    }
    json(&command.output().unwrap())
}

#[test]
fn sql_rename_query_stdin() {
    assert_eq!(rename_report("new.diff")["warnings"], serde_json::json!([]));
}

#[test]
fn sql_rename_edited_query_file() {
    assert_eq!(
        rename_report("edited.diff")["warnings"],
        serde_json::json!([])
    );
}

#[test]
fn sql_rename_copy_without_source_in_checkout() {
    assert_eq!(
        rename_report("copy.diff")["warnings"],
        serde_json::json!([])
    );
}

#[test]
fn sql_rename_diagnostics_cover_both_paths() {
    for (diff, destination, reason) in [
        ("view.diff", "sql/view.sql", "SQL object definition"),
        ("removed-view.diff", "sql/new.sql", "SQL object definition"),
        (
            "broken.diff",
            "sql/broken.sql",
            "SQL file with a parse error",
        ),
        (
            "missing.diff",
            "sql/missing.sql",
            "SQL file with unavailable contents",
        ),
    ] {
        let report = rename_report(diff);
        let warnings = report["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 2, "{diff}: {report}");
        for path in ["sql/old.sql", destination] {
            assert!(
                warnings.iter().any(|warning| {
                    warning["file"] == path && warning["message"].as_str().unwrap().contains(reason)
                }),
                "{diff}: {report}"
            );
        }
    }
}

#[test]
fn sql_rename_query_before_checkout_moves() {
    let fixture = saved_fixture::materialize("test-plan", "sql-renames");
    let root = fixture.path();
    std::fs::rename(root.join("sql/new.sql"), root.join("sql/old.sql")).unwrap();
    let diff = root.join("new.diff");
    let report = json(&plan(
        root,
        "bun",
        &["--diff", diff.to_str().unwrap(), "--json"],
    ));
    assert_eq!(report["warnings"], serde_json::json!([]), "{report}");
}

fn assert_sql_copy_warnings(diff: &str, expected: &[&str], reason: &str) {
    let fixture = saved_fixture::materialize("test-plan", "sql-copies");
    let root = fixture.path();
    let patch = root.join(diff);
    let report = json(&plan(
        root,
        "bun",
        &["--diff", patch.to_str().unwrap(), "--json"],
    ));
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), expected.len(), "{report}");
    for path in expected {
        assert!(
            warnings.iter().any(|warning| {
                warning["file"] == *path && warning["message"].as_str().unwrap().contains(reason)
            }),
            "{report}"
        );
    }
}

#[test]
fn sql_copy_view_warns_only_for_destination() {
    assert_sql_copy_warnings("view.diff", &["sql/view.sql"], "SQL object definition");
}

#[test]
fn sql_copy_parse_error_warns_only_for_destination() {
    assert_sql_copy_warnings(
        "broken.diff",
        &["sql/broken.sql"],
        "SQL file with a parse error",
    );
}

#[test]
fn sql_copy_preserves_source_edit_removing_a_view() {
    assert_sql_copy_warnings(
        "edited-source.diff",
        &["sql/old.sql", "sql/view.sql"],
        "SQL object definition",
    );
}
