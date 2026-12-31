use super::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use std::path::PathBuf;

#[test]
fn finite_queries_keep_their_correlated_fields() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/issue-9788");
    let path = root.join("demo.mts");
    let mut options = EmbeddedSqlOptions::configured("db", &[]);
    options.executor_type_names = vec!["PoolClient".into(), "TransactionQuery".into()];
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let texts = |line| {
        let call = facts.calls.iter().find(|c| c.line == line).unwrap();
        let mut sql: Vec<_> = call.variants.iter().map(|v| v.sql_text.as_str()).collect();
        sql.sort_unstable();
        sql
    };
    assert_eq!(
        texts(4),
        ["COPY blue (id) FROM STDIN", "COPY red (id) FROM STDIN"]
    );
    assert_eq!(
        texts(9),
        [
            "SELECT b.id FROM blue b LIMIT 1",
            "SELECT b.id FROM blue b WHERE b.active LIMIT 1",
            "SELECT r.id FROM red r LIMIT 1",
            "SELECT r.id FROM red r WHERE r.active LIMIT 1",
        ]
    );
    let scans = texts(21);
    assert_eq!(scans.len(), 4);
    for op in [">", ">="] {
        assert!(scans.contains(&format!("WITH x AS (SELECT id FROM items WHERE a_id {op} $1), y AS (SELECT id FROM red UNION ALL SELECT id FROM blue ) SELECT * FROM x").as_str()));
        assert!(scans.contains(&format!("WITH x AS (SELECT id FROM items WHERE b_id {op} $1), y AS (SELECT 2) SELECT * FROM x").as_str()));
    }
    assert_eq!(
        texts(31),
        [
            "SELECT j FROM red LIMIT 1",
            "SELECT k FROM red LIMIT 1",
            "SELECT x FROM blue LIMIT 1"
        ]
    );
}

#[test]
fn finite_queries_preserve_import_order_and_subsets() {
    use super::{ImportKind, ImportRequest, ImportedLiterals};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/issue-9767/demo.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    let mut imports = ImportedLiterals::default();
    imports.insert(
        &ImportRequest {
            specifier: "./data.mts".into(),
            imported: "names".into(),
            local: "names".into(),
            kind: ImportKind::Filter,
        },
        vec!["red".into(), "blue".into()],
    );
    let mut texts = |line| {
        let call = facts.calls.iter_mut().find(|c| c.line == line).unwrap();
        call.resolve_imports(&imports);
        let mut sql: Vec<_> = call.variants.iter().map(|v| v.sql_text.clone()).collect();
        sql.sort();
        sql
    };
    assert_eq!(texts(5),["SELECT * FROM (SELECT 'red'::text AS label,id FROM red UNION ALL SELECT 'blue'::text,id FROM blue) u"]);
    assert_eq!(
        texts(30),
        [
            "SELECT ()",
            "SELECT (EXISTS (SELECT 1 FROM blue))",
            "SELECT (EXISTS (SELECT 1 FROM red) OR EXISTS (SELECT 1 FROM blue))",
            "SELECT (EXISTS (SELECT 1 FROM red))",
        ]
    );
    assert_eq!(
        texts(35),
        [
            "SELECT id FROM blue LIMIT 1 FOR UPDATE",
            "SELECT id FROM red LIMIT 1 FOR UPDATE"
        ]
    );
}

#[test]
fn finite_queries_filter_lookup_rows_before_projection() {
    use super::{ImportKind, ImportRequest, ImportedLiterals};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/issue-9767-guards/demo.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    let mut imports = ImportedLiterals::default();
    imports.insert_rows(
        &ImportRequest {
            specifier: "../issue-9767/data.mts".into(),
            imported: "lookup".into(),
            local: "lookup".into(),
            kind: ImportKind::Lookup,
        },
        [("b", "blue"), ("r", "red")]
            .into_iter()
            .map(|(k, table)| {
                [
                    ("".into(), k.into()),
                    ("label".into(), k.into()),
                    ("table".into(), table.into()),
                ]
                .into()
            })
            .collect(),
    );
    imports.insert_rows(
        &ImportRequest {
            specifier: "./reverse.mts".into(),
            imported: "reverse".into(),
            local: "reverse".into(),
            kind: ImportKind::Lookup,
        },
        [("b", "red"), ("r", "blue")]
            .into_iter()
            .map(|(k, table)| [("".into(), k.into()), ("table".into(), table.into())].into())
            .collect(),
    );
    assert_eq!(facts.calls.len(), 10);
    imports.insert(
        &ImportRequest {
            specifier: "../issue-9767/data.mts".into(),
            imported: "names".into(),
            local: "names".into(),
            kind: ImportKind::Filter,
        },
        vec!["red".into(), "blue".into()],
    );
    for call in &mut facts.calls[6..] {
        call.resolve_imports(&imports);
        assert!(call.variants.is_empty());
    }
    let copies = &mut facts.calls[5];
    copies.resolve_imports(&imports);
    let mut texts: Vec<_> = copies
        .variants
        .iter()
        .map(|v| v.sql_text.as_str())
        .collect();
    texts.sort_unstable();
    assert_eq!(
        texts,
        [
            "SELECT  FROM ",
            "SELECT blue.id FROM blue",
            "SELECT red.id FROM red",
            "SELECT red.id,blue.id FROM red,blue"
        ]
    );
    facts.calls[4].resolve_imports(&imports);
    assert!(facts.calls[4].variants.is_empty());
    assert!(facts.calls[3].variants.is_empty());
    for (call, expected) in facts.calls.iter_mut().zip([
        "SELECT r FROM red FOR UPDATE",
        "SELECT b FROM blue",
        "SELECT * FROM blue",
    ]) {
        call.resolve_imports(&imports);
        assert_eq!(
            call.variants
                .iter()
                .map(|v| v.sql_text.as_str())
                .collect::<Vec<_>>(),
            [expected]
        );
    }
}

fn mapped_texts(file: &str, line: u32) -> Vec<String> {
    use super::{ImportKind, ImportRequest, ImportedLiterals};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-statement-policy/fixture/issue-11391")
        .join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_embedded_sql_from_source(
        &path,
        &source,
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
    assert_eq!(mapped_texts("sample.mts", 13), [expected.as_str()]);
    assert_eq!(mapped_texts("sample.mts", 9), [expected]);
}

// Each case must distinguish a safe read from a potentially changed array.
// Supply closed imports directly so an unrelated module escape cannot mask a bug.
macro_rules! mapped_boundary {
    ($name:ident, $file:literal, $line:literal) => {
        #[test]
        fn $name() {
            let before = mapped_texts("after.mts", 9);
            assert_eq!(before.len(), 1);
            assert!(mapped_texts($file, $line).is_empty());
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
