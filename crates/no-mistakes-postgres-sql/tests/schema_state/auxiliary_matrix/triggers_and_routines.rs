#[test]
fn replayed_trigger_and_policy_comments_support_postgres_literal_forms() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-parser-review"),
        &["object_comment_literals.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let subject = state.relation("public", "comment_subject").unwrap();
    assert_eq!(
        subject.triggers["dollar_trigger"].comment.as_deref(),
        Some("Dollar-quoted trigger")
    );
    assert_eq!(
        subject.triggers["joined_trigger"].comment.as_deref(),
        Some("Joined trigger")
    );
    assert_eq!(
        subject.policies["dollar_policy"].comment.as_deref(),
        Some("Dollar-quoted policy")
    );
    assert_eq!(
        subject.policies["joined_policy"].comment.as_deref(),
        Some("Joined policy")
    );
}

#[test]
fn quoted_negative_trigger_arguments_replay_and_unquoted_negative_arguments_fail() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-parser-review"),
        &["1_trigger_arguments.sql", "2_invalid_trigger.sql"],
    );
    let state = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    let subject = state.relation("public", "argument_subject").unwrap();
    assert!(subject.triggers["accepted"].definition.contains("('-42')"));
    assert!(!subject.triggers.contains_key("rejected"));
    assert_eq!(
        loaded[1]
            .1
            .ddl_facts()
            .unanalyzable_statements
            .iter()
            .map(|statement| (statement.line, statement.valid_unsupported))
            .collect::<Vec<_>>(),
        [(1, false)]
    );
    assert!(state.relation("public", "after_invalid_trigger").is_some());
}

#[test]
fn replay_matches_qualified_builtin_routine_signatures() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-parser-review"),
        &["routine_signatures.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let functions = state.functions.iter().collect::<Vec<_>>();
    let [(key, function)] = functions.as_slice() else {
        panic!(
            "expected one surviving function: {:?}",
            state.functions.keys()
        );
    };
    assert_eq!(key.name, "display_score");
    assert_eq!(key.argument_types, ["integer"]);
    assert!(function.body.as_deref().unwrap().contains("input + 1"));
}
