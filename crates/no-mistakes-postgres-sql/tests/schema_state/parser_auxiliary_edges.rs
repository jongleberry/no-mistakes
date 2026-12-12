use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{SchemaFunction, SchemaFunctionKey, SchemaRelationKind};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-parser-edge-cases"), files);
    let migrations: Vec<_> = loaded
        .iter()
        .map(|(path, facts)| (path.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&migrations)
}

fn function<'a>(state: &'a SchemaState, name: &str, arguments: &[&str]) -> &'a SchemaFunction {
    &state.functions[&SchemaFunctionKey {
        schema: "parser_coverage".into(),
        name: name.into(),
        argument_types: arguments.iter().map(ToString::to_string).collect(),
    }]
}

#[test]
fn routine_identity_ignores_output_arguments_and_type_modifiers_in_comments() {
    let state = replay(&["1_routine_declarations.sql"]);
    let phase = &state.enums[&("parser_coverage".into(), "phase".into())];
    assert_eq!(phase.values, ["pending", "running", "finished"]);
    assert_eq!(phase.comment.as_deref(), Some("Lifecycle"));
    assert_eq!(
        function(&state, "make_phase", &[]).arguments[0]
            .mode
            .as_deref(),
        Some("OUT")
    );
    assert_eq!(
        function(&state, "score", &["numeric"]).comment.as_deref(),
        Some("Decimal score")
    );
    assert_eq!(
        function(&state, "score", &["text"]).comment.as_deref(),
        Some("Quoted\nscore")
    );
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
}

#[test]
fn atomic_routine_calls_with_explicit_argument_types_drive_cascade() {
    let files = [
        "1_routine_declarations.sql",
        "2_atomic_routines.sql",
        "3_drop_atomic_dependency.sql",
    ];
    let before = replay(&files[..2]);
    for name in ["add_score", "get_score"] {
        let body = function(&before, name, &["integer"])
            .body
            .as_deref()
            .unwrap();
        assert!(body.contains("parser_coverage.adjust("), "{body}");
    }
    let after = replay(&files);
    for name in ["add_score", "get_score"] {
        assert!(
            !after.functions.keys().any(|routine| routine.name == name),
            "{name}"
        );
    }
    assert!(function(&after, "adjust", &["text"]).has_proven_identity());
}

#[test]
fn replay_withholds_complex_wildcards_and_preserves_proven_output_aliases() {
    let state = replay(&["4_view_shapes.sql"]);
    let relation = |name| state.relation("public", name).unwrap();
    let view = |name| relation(name).view.as_ref().unwrap();
    let mixed = view("parser_mixed");
    assert!(mixed.has_proven_definition());
    assert_eq!(
        mixed.definition,
        "SELECT zeta, alpha, 42 AS marker FROM public.parser_shape"
    );
    let cte = view("parser_cte");
    assert!(cte.has_proven_definition());
    assert_eq!(
        cte.definition,
        "WITH source AS (SELECT zeta FROM public.parser_shape) SELECT zeta FROM source"
    );
    for name in ["parser_derived", "parser_union", "parser_nested"] {
        assert!(!view(name).has_proven_definition(), "{name}");
    }
    assert_eq!(
        view("parser_expression").definition,
        "SELECT 1 + 2 AS \"External Name\""
    );
    let union = view("parser_aliased_union");
    assert!(!union.has_proven_definition());
    assert_eq!(
        union.definition,
        "SELECT zeta FROM public.parser_shape UNION ALL SELECT alpha FROM public.parser_shape"
    );
    assert!(state.relation("public", "parser_materialized").is_none());
    assert!(state.relation("public", "parser_absent_final").is_none());
    let materialized = relation("parser_materialized_final");
    assert_eq!(
        materialized.view.as_ref().unwrap().definition,
        "SELECT zeta FROM public.parser_shape"
    );
    assert_eq!(materialized.kind, SchemaRelationKind::MaterializedView);
    assert_eq!(materialized.comment.as_deref(), Some("Materialized shape"));
    assert_eq!(
        relation("parser_shape").columns[0].comment.as_deref(),
        Some("Order marker")
    );
}

#[test]
fn constraint_trigger_keeps_its_referenced_relation_through_renames() {
    let state = replay(&["5_trigger_relation.sql"]);
    let trigger = &state
        .relation("public", "parser_trigger_source")
        .unwrap()
        .triggers["parser_ref"];
    assert_eq!(
        trigger.referenced_table,
        Some(("public".into(), "parser_trigger_reference_new".into()))
    );
    assert_eq!(trigger.comment.as_deref(), Some("observes reference"));
    assert!(
        trigger.definition.contains("UPDATE OF new_id"),
        "{}",
        trigger.definition
    );
    assert!(trigger.definition.contains("parser_trigger_reference_new"));
    assert!(
        trigger
            .definition
            .contains("'false', 'QuotedArg', 'hello\nworld'"),
        "{}",
        trigger.definition
    );
}

#[test]
fn malformed_trigger_arguments_and_comment_literals_do_not_create_false_facts() {
    let state = replay(&["6_malformed_trigger_and_comment.sql"]);
    let table = state.relation("public", "parser_bad_input").unwrap();
    assert!(!table.triggers.contains_key("broken_argument"));
    assert_eq!(table.triggers["retained"].comment, None);
    assert!(state.relation("public", "parser_after_malformed").is_some());
    assert!(!state.opaque_statements.is_empty());
}
