use super::{rows, run, stdout};

#[test]
fn only_selected_exported_constants_are_sql() {
    let output = run(&[
        "src/queries.mts",
        "--sql-constant=src/queries.mts#insertItem",
        "--sql-constant=src/queries.mts#resetInventory",
        "--sql-constant=src/queries.mts#sample",
        "--sql-constant=src/queries.mts#mutable",
        "--sql-constant=src/queries.mts#alias",
        "--json",
    ]);
    let report = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        rows(&report, "relations", &["line", "access", "relation"]),
        ["1 write items", "3 write inventory"]
    );
    assert!(rows(&report, "unresolved", &["reason"]).is_empty());
}

#[test]
fn malformed_constant_selectors_fail_before_reading_files() {
    for bad in ["bad", "#x", "missing.ts#", "a.ts#1", "b.ts#x"] {
        let output = run(&["missing.ts", "--sql-constant", bad]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("expected FILE#NAME"));
    }
}

#[test]
fn missing_exports_reject_the_whole_selection() {
    for name in ["missingQuery", "privateQuery"] {
        let output = run(&[
            "src/queries.mts",
            "--sql-constant=src/queries.mts#insertItem",
            &format!("--sql-constant=src/queries.mts#{name}"),
            "--json",
        ]);
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("src/queries.mts") && error.contains(name),
            "{error}"
        );
    }
}

#[test]
fn hash_in_module_path_is_preserved() {
    let output = run(&[
        "src/query#archive.mts",
        "--sql-constant=src/query#archive.mts#statement",
        "--sql-constant=src/query#archive.mts#forwarded",
        "--sql-constant=src/query#archive.mts#queries",
        "--sql-constant=src/query#archive.mts#default",
        "--sql-constant=src/query#archive.mts#computed",
        "--json",
    ]);
    let report = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        rows(&report, "relations", &["file", "relation"]),
        ["src/query#archive.mts archived_items"]
    );
}
