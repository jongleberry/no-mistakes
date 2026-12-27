use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use no_mistakes::codebase::rules::run_filesystem_rules_with_files;
use std::path::PathBuf;

const RULE: &str = "postgres-redundant-index";

fn fixture(name: &'static str) -> (&'static str, PathBuf, PathBuf) {
    let root = rules_path(RULE, "fixture", name);
    let config = root.join(".no-mistakes.yml");
    (name, root, config)
}

fn with_config(case: &'static str, name: &str, config: &str) -> (&'static str, PathBuf, PathBuf) {
    (
        case,
        rules_path(RULE, "fixture", name),
        rules_path(RULE, "configs", config),
    )
}

fn lines(report: &serde_json::Value, case: &str) -> Vec<(String, u64)> {
    let mut lines: Vec<_> = report[case]["report"]["rules"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: {report:#}"))
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap().to_owned(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    lines.sort_unstable();
    lines
}

fn at(file: &str, line: u64) -> (String, u64) {
    (format!("migrations/{file}"), line)
}

#[test]
fn postgres_redundant_index_session_state_check_json_snapshot() {
    let report = assert_saved_fixture_report(
        "postgres_redundant_index_session_state",
        &[
            fixture("session-temporary-visibility"),
            with_config(
                "session-temporary-visibility-per-file",
                "session-temporary-visibility",
                "repeated-session-per-file.yml",
            ),
            fixture("session-temporary-drop"),
            fixture("session-transactions"),
            fixture("session-runner-boundaries"),
            with_config(
                "session-runner-boundaries-session-per-file",
                "session-runner-boundaries",
                "repeated-session-per-file.yml",
            ),
            with_config(
                "session-runner-boundaries-transaction-per-file",
                "session-runner-boundaries",
                "repeated-transaction-per-file.yml",
            ),
            fixture("session-drop-table-scope"),
            fixture("session-temporary-discard"),
            fixture("session-edge-statements"),
            fixture("session-review-regressions"),
            fixture("repeated-incomplete-inheritance"),
            with_config(
                "repeated-incomplete-inheritance-per-file",
                "repeated-incomplete-inheritance",
                "repeated-session-per-file.yml",
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(
        lines(&report, "session-temporary-visibility"),
        [at("0004.sql", 1)]
    );
    assert_eq!(
        lines(&report, "session-temporary-visibility-per-file"),
        [at("0003.sql", 1), at("0004.sql", 1)]
    );
    assert_eq!(
        lines(&report, "session-temporary-drop"),
        [at("0002.sql", 1), at("0002.sql", 2), at("0002.sql", 3)]
    );
    assert_eq!(
        lines(&report, "session-transactions"),
        [at("0002.sql", 1), at("0002.sql", 3), at("0004.sql", 4)]
    );
    assert_eq!(
        lines(&report, "session-runner-boundaries"),
        [at("0006.sql", 2), at("0008.sql", 1)]
    );
    assert_eq!(
        lines(&report, "session-runner-boundaries-session-per-file"),
        [at("0004.sql", 1), at("0008.sql", 1)]
    );
    assert_eq!(
        lines(&report, "session-runner-boundaries-transaction-per-file"),
        [at("0004.sql", 1), at("0006.sql", 2), at("0008.sql", 1)]
    );
    assert_eq!(
        lines(&report, "session-drop-table-scope"),
        [at("0003.sql", 1), at("0003.sql", 2)]
    );
    // DISCARD TEMP makes the unqualified index in 0004 a duplicate of
    // the explicit public.audit index in 0003.
    assert_eq!(
        lines(&report, "session-temporary-discard"),
        [at("0004.sql", 2), at("0005.sql", 2), at("0005.sql", 3)]
    );
    assert_eq!(
        lines(&report, "session-edge-statements"),
        [at("0005.sql", 2), at("0005.sql", 3)]
    );
    // Unresolved ancestry and renames, repeated temporary policies, unknown savepoints,
    // DISCARD after incomplete files, and cascading temporary drops.
    assert_eq!(
        lines(&report, "session-review-regressions"),
        [at("0006.sql", 1), at("0012.sql", 1), at("0021.sql", 1)]
    );
    // An incomplete file may hide a temporary table, so a shared session stops
    // comparing indexes on unqualified tables; a per-file session resumes after it.
    assert!(lines(&report, "repeated-incomplete-inheritance").is_empty());
    assert_eq!(
        lines(&report, "repeated-incomplete-inheritance-per-file"),
        [at("0005.sql", 2), at("0005.sql", 3)]
    );
}

#[test]
fn postgres_redundant_index_session_follows_migration_order_not_input_order() {
    let (_, root, config) = fixture("session-runner-boundaries");
    let mut files: Vec<_> = (1..=6)
        .map(|index| root.join(format!("migrations/000{index}.sql")))
        .collect();
    files.reverse();
    let findings = run_filesystem_rules_with_files(&root, Some(&config), &files).unwrap();
    let lines: Vec<_> = findings
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(lines, [("migrations/0006.sql", 2)]);
}

#[test]
fn postgres_redundant_index_opaque_state_check_json_snapshot() {
    let report = assert_saved_fixture_report(
        "postgres_redundant_index_opaque_state",
        &[
            fixture("session-opaque-state"),
            fixture("identifier-truncation"),
            fixture("foreign-table-cascade"),
            fixture("copy-stdin-do-payload"),
        ],
        &[],
        &[],
    );
    // Built-in calls stay transparent; an opaque call, table function, or unresolved
    // set_config suspends comparison until the default search_path returns.
    assert_eq!(lines(&report, "session-opaque-state"), [at("0003.sql", 1)]);
    assert_eq!(
        lines(&report, "identifier-truncation"),
        [at("0002.sql", 1), at("0002.sql", 2), at("0002.sql", 3)]
    );
    assert_eq!(lines(&report, "foreign-table-cascade"), [at("0005.sql", 1)]);
    assert_eq!(lines(&report, "copy-stdin-do-payload"), [at("0002.sql", 4)]);
}
