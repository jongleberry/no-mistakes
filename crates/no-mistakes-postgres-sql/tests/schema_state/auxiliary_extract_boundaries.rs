use super::{fixture_dir, load_sql_files, SchemaCoverageCategory, SchemaState};
use no_mistakes_postgres_sql::{SchemaFunctionKey, SqlSchemaEventKind};

fn replay(filenames: &[&str]) -> SchemaState {
    let files = load_sql_files(&fixture_dir("ddl-auxiliary-extract-boundaries"), filenames);
    let refs: Vec<_> = files
        .iter()
        .map(|(name, facts)| (name.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn modeled_relation_objects_and_comments_leave_no_opaque_events() {
    let state = replay(&["1_modeled_relation_objects.sql"]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let relation = state.relation("public", "comments_target").unwrap();
    assert_eq!(relation.comment.as_deref(), Some("table comment"));
    assert_eq!(relation.columns[1].comment.as_deref(), Some("local column"));
    assert_eq!(
        relation
            .policies
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["retained"]
    );
    assert_eq!(
        relation
            .triggers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["retained"]
    );
    assert!(relation.coverage.all_proven());
}

#[test]
fn unresolved_trigger_syntax_stays_opaque_and_misqualified_comments_cannot_overwrite_local_facts() {
    let state = replay(&[
        "1_modeled_relation_objects.sql",
        "2_unresolved_relation_objects.sql",
    ]);
    let relation = state.relation("public", "comments_target").unwrap();
    assert_eq!(relation.columns[1].comment.as_deref(), Some("local column"));
    assert!(relation.coverage.columns.is_proven());
    assert!(!relation.coverage.triggers.is_proven());
    assert_eq!(
        relation
            .triggers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["retained"]
    );
    assert_eq!(state.opaque_statements.len(), 2);
    for item in &state.opaque_statements {
        assert_eq!(item.categories, [SchemaCoverageCategory::Triggers]);
    }
    assert_eq!(
        state.opaque_statements[0].target,
        Some(("public".into(), "comments_target".into()))
    );
    assert_eq!(state.opaque_statements[1].target, None);
}

#[test]
fn unmodeled_foreign_column_options_only_report_column_uncertainty() {
    let files = load_sql_files(
        &fixture_dir("ddl-auxiliary-extract-boundaries"),
        &["3_foreign_column_option.sql"],
    );
    assert!(files[0].1.unanalyzable_statements.is_empty());
    let [event] = files[0].1.schema_events.as_slice() else {
        panic!("{:?}", files[0].1.schema_events);
    };
    let SqlSchemaEventKind::OpaqueAlter {
        table,
        categories,
        partition,
        ..
    } = &event.kind
    else {
        panic!("{event:?}");
    };
    assert_eq!(table.schema.as_deref(), Some("public"));
    assert_eq!(table.name, "reporting_source");
    assert_eq!(categories, &[SchemaCoverageCategory::Columns]);
    assert_eq!(partition, &None);
}

#[test]
fn view_layout_requires_proven_ordering_labels_and_a_known_nonempty_wildcard_source() {
    let state = replay(&["4_view_projection_and_array_signature.sql"]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    for name in [
        "view_duplicate_label",
        "view_multiple_sources",
        "view_empty_source",
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(!view.has_proven_definition(), "{name}");
    }
    let ordered = state
        .relation("public", "view_implicit_order")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(ordered.has_proven_definition());
    assert_eq!(
        ordered.definition,
        "SELECT id + 1 AS first_output, label AS second_output FROM public.projection_input ORDER BY 2"
    );
}

#[test]
fn postgres_array_type_alias_accepts_a_multidimensional_comment_signature() {
    let state = replay(&["4_view_projection_and_array_signature.sql"]);
    let array = &state.functions[&SchemaFunctionKey {
        schema: "public".into(),
        name: "describe_array".into(),
        argument_types: vec!["integer[]".into()],
    }];
    assert_eq!(array.comment.as_deref(), Some("same array identity"));
}
