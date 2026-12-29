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
        .args([
            "query.ts",
            "positions.ts",
            "interpolations.ts",
            "continued.ts",
            "boundaries.ts",
            "prefixes.ts",
        ])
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
            "boundaries.ts 4 config.table write",
            "boundaries.ts 15 config.target write",
            "boundaries.ts 18 config.source read",
            "boundaries.ts 24 config.inline write",
            "boundaries.ts 27 config.bound read",
            "boundaries.ts 31 config.choice read",
            "interpolations.ts 5 options.source read",
            "interpolations.ts 6 options.source read",
            "interpolations.ts 7 options.source read",
            "interpolations.ts 7 options.target write",
            "positions.ts 5 options.target write",
            "positions.ts 9 options.other read",
            "positions.ts 9 options.source read",
            "positions.ts 15 options.source read",
            "positions.ts 16 options.target write",
            "prefixes.ts 4 config.closed read",
            "prefixes.ts 8 config.nested read",
            "prefixes.ts 25 config.comment read",
            "query.ts 5 settings.storage.bucket write",
            "query.ts 9 settings.storage.bucket read",
        ]
    );
    let unresolved = rows(&result, "unresolved", &["file", "line", "reason"]);
    assert!(unresolved.contains(&"interpolations.ts 5 dynamic-relation".to_string()));
    assert!(unresolved.contains(&"continued.ts 4 unread-append".to_string()));
    assert!(unresolved.contains(&"query.ts 5 unread-append".to_string()));
    assert!(unresolved.contains(&"positions.ts 15 dynamic-relation".to_string()));
}
