use super::{rows, stdout, Command, TAGS};

#[test]
fn runtime_relations_keep_diagnostics_and_only_identify_table_slots() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/runtime"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "sql-relations",
            "--root",
            root,
            "--json",
            "--import-specifier",
            "@example/db",
        ])
        .args(TAGS)
        .args(["query.ts", "positions.ts"])
        .output()
        .unwrap();
    let result = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        rows(
            &result,
            "dynamicRelations",
            &["file", "line", "memberPath", "access"]
        ),
        [
            "positions.ts 5 options.target write",
            "positions.ts 9 options.other read",
            "positions.ts 9 options.source read",
            "positions.ts 15 options.source read",
            "positions.ts 16 options.target write",
            "query.ts 5 settings.storage.bucket write",
            "query.ts 9 settings.storage.bucket read",
        ]
    );
    let unresolved = rows(&result, "unresolved", &["file", "line", "reason"]);
    assert!(unresolved.contains(&"query.ts 5 unread-append".to_string()));
    assert!(unresolved.contains(&"positions.ts 15 dynamic-relation".to_string()));
}
