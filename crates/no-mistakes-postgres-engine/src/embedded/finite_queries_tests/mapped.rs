use crate::embedded::{
    extract_embedded_sql_from_source, EmbeddedSqlOptions, ImportKind, ImportRequest,
    ImportedLiterals,
};
use std::path::Path;

macro_rules! mapped_texts {
    ($file:literal, $line:expr) => {
        recovered(
            $file,
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../test-cases/rules/postgres-sql-statement-policy/fixture/issue-11391/",
                $file
            )),
            $line,
        )
    };
}

fn recovered(file: &str, source: &str, line: u32) -> Vec<String> {
    let mut facts = extract_embedded_sql_from_source(
        Path::new(file),
        source,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    let mut imports = ImportedLiterals::default();
    imports.insert(
        &ImportRequest {
            specifier: "./tables.mts".into(),
            imported: "tables".into(),
            local: "tables".into(),
            kind: ImportKind::Filter,
        },
        ["a", "b", "c", "d"].map(String::from).into(),
    );
    let call = facts.calls.iter_mut().find(|c| c.line == line).unwrap();
    call.resolve_imports(&imports);
    call.variants.iter().map(|v| v.sql_text.clone()).collect()
}

#[test]
fn mapped_const_join_preserves_all_four_arms_in_order() {
    let arms = ["a", "b", "c", "d"].map(|t| format!(
        "SELECT '{t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY {t}__default ORDER BY batch_id LIMIT $1) AS sample"
    ));
    let expected = format!(
        "WITH samples AS ({}) SELECT * FROM samples",
        arms.join(" UNION ALL ")
    );
    assert_eq!(mapped_texts!("sample.mts", 13), [expected.as_str()]);
    assert_eq!(mapped_texts!("sample.mts", 9), [expected]);
}

// Each case must distinguish a safe read from a potentially changed array.
// Supply closed imports directly so an unrelated module escape cannot mask a bug.
macro_rules! mapped_boundary {
    ($name:ident, $file:literal, $line:literal) => {
        #[test]
        fn $name() {
            let before = mapped_texts!("after.mts", 9);
            assert_eq!(before.len(), 1);
            assert!(mapped_texts!($file, $line).is_empty());
        }
    };
}

mapped_boundary!(mapped_const_join_push, "unsafe.mts", 11);
mapped_boundary!(mapped_const_join_sort, "unsafe.mts", 20);
mapped_boundary!(mapped_const_join_reverse, "unsafe.mts", 29);
mapped_boundary!(mapped_const_join_splice, "unsafe.mts", 38);
mapped_boundary!(mapped_const_join_index_write, "unsafe.mts", 47);
mapped_boundary!(mapped_const_join_reassignment, "unsafe.mts", 56);
mapped_boundary!(mapped_const_join_mutated_alias, "unsafe.mts", 66);
mapped_boundary!(mapped_const_join_loop, "unsafe.mts", 75);
mapped_boundary!(mapped_const_join_callback, "unsafe.mts", 86);
mapped_boundary!(mapped_const_join_unknown_consumer, "escape.mts", 10);
