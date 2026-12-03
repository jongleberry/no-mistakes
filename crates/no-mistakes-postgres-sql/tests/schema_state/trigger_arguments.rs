use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn trigger_replay_preserves_postgres_argument_values_and_rejects_routine_declarations() {
    let root = fixture_dir("ddl-trigger-arguments");
    let files = load_sql_files(&root, &["1_supported.sql", "2_invalid.sql"]);
    assert!(files[0].1.unanalyzable_statements.is_empty());
    let failures: Vec<_> = files[1]
        .1
        .unanalyzable_statements
        .iter()
        .map(|failure| failure.line)
        .collect();
    assert_eq!(failures, [1, 3, 5, 7, 11, 13]);
    let state =
        SchemaState::from_named_files(&[(&files[0].0, &files[0].1), (&files[1].0, &files[1].1)]);
    let table = state.relation("public", "argument_examples").unwrap();
    assert_eq!(
        table
            .triggers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["records_values", "retained"]
    );
    let definition = &table.triggers["records_values"].definition;
    for argument in [
        "'select'",
        "'null'",
        "'false'",
        "'CamelCase'",
        "'42'",
        "'00042.0'",
        "'2147483647'",
        "'002147483648'",
        "'regular'",
        "'escaped\nline'",
        "'café'",
        "'dollar, quote''s'",
        "'line one line two'",
    ] {
        assert!(definition.contains(argument), "{argument:?}: {definition}");
    }
}
