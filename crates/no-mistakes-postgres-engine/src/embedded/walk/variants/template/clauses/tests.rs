use super::*;
use crate::embedded::tests::{fixture, read_fixture};
use crate::embedded::walk::imported::clause_args_test_counter;
use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions};

#[test]
fn unknown_callees_skip_argument_classification() {
    let path = fixture("identifier-clause-lazy-args.ts");
    let source = read_fixture("identifier-clause-lazy-args.ts");
    no_mistakes_ts_facts::ast::with_program(&path, &source, |program, source| {
        let functions = LocalFunctions::collect(program, source, &[]);
        let classifications = std::cell::Cell::new(0);
        assert_eq!(
            known_helper_args(&functions, "knownTable", || {
                classifications.set(classifications.get() + 1);
                Some(Vec::<()>::new())
            }),
            Some(vec![])
        );
        assert!(known_helper_args(&functions, "missing", || -> Option<()> {
            panic!("unknown helpers must not classify arguments")
        })
        .is_none());
        assert_eq!(classifications.get(), 1);
    })
    .expect("saved fixture parses");

    clause_args_test_counter::reset();
    let calls = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .calls;
    let classified = clause_args_test_counter::take();
    let known_call = source.find("knownTable()}").unwrap() as u32;
    let unknown_call = source.find("missing(").unwrap() as u32;
    assert!(
        !classified.contains(&unknown_call),
        "unknown helpers must never enter clause_args: {classified:?}"
    );
    // Checking the real boundary catches eager call_clause wiring even when
    // known_helper_args still correctly skips its supplied closure in isolation.
    assert_eq!(classified, [known_call]);
    assert_eq!(calls.len(), 2, "{calls:#?}");
    assert_eq!(calls[0].variants.len(), 1, "known helpers still recover");
    assert!(calls[0].variants[0].sql_text.contains("FROM orders"));
    assert!(calls[1].is_unanalyzable(), "{:#?}", calls[1]);
}

#[test]
fn const_array_join_preserves_quoted_columns() {
    let calls = extract_embedded_sql_from_source(
        &fixture("const-array-join.ts"),
        &read_fixture("const-array-join.ts"),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .calls;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].variants.len(), 1);
    assert_eq!(
        calls[0].variants[0].sql_text,
        r#"SELECT "a", "b" FROM items"#
    );
}

#[test]
fn pushed_lists_and_counted_parameters_give_exact_text() {
    let calls = extract_embedded_sql_from_source(
        &fixture("local-lists.ts"),
        &read_fixture("local-lists.ts"),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .calls;
    let texts: Vec<(Vec<&str>, bool)> = calls
        .iter()
        .map(|call| {
            let texts = call
                .variants
                .iter()
                .map(|variant| variant.sql_text.as_str());
            (texts.collect(), call.variants_truncated())
        })
        .collect();
    assert_eq!(
        texts,
        [
            (
                vec!["SELECT 1 FROM a WHERE x = $1 AND y = sql_placeholder_1 AND z = sql_placeholder_2::int"],
                false
            ),
            (
                vec![
                    "SELECT 1 WHERE a LIMIT 1",
                    "SELECT 1 WHERE a AND b AND c LIMIT 1"
                ],
                false
            ),
            (vec!["SELECT 1 WHERE b"], true),
            (vec!["SELECT a, b"], false),
            (vec!["SELECT 1 FROM a"], false),
            (
                vec!["SELECT 1  LIMIT 1", "SELECT 1 WHERE (b) LIMIT 1"],
                false
            ),
        ]
    );
}

#[test]
fn lookup_disjoint_empty_list_is_not_a_new_relation() {
    let calls = extract_embedded_sql_from_source(
        &fixture("local-lists.ts"),
        &read_fixture("local-lists.ts"),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .calls;
    let empty = &calls[2];
    assert!(empty.variants_truncated());
    assert!(empty.variants.iter().all(|v| v.lookup_disjoint));
}
