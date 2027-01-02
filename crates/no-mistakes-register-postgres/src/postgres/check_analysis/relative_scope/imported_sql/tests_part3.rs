#[test]
fn local_mutation_helpers_keep_early_return_alternatives() {
    let calls = caller_calls(&run("local-builder-helpers"));
    for (line, cte) in [(22, false), (40, true)] {
        let call = calls.iter().find(|call| call.line == line).expect("call");
        assert_eq!(call.kind, EmbeddedSqlKind::Dynamic, "{call:?}");
        assert_eq!(call.variants.len(), 2, "{call:?}");
        assert!(
            call.variants
                .iter()
                .any(|variant| variant.sql_text.contains("EXISTS (SELECT 1 FROM hidden_nodes")),
            "{call:?}"
        );
        assert!(
            call.variants
                .iter()
                .any(|variant| variant.sql_text.contains("false AS is_hidden")),
            "{call:?}"
        );
        assert!(
            call.variants.iter().all(|variant| {
                !(variant.sql_text.contains("EXISTS (SELECT 1 FROM hidden_nodes")
                    && variant.sql_text.contains("false AS is_hidden"))
            }),
            "the alternatives must not merge into one statement: {call:?}"
        );
        assert_eq!(
            call.variants
                .iter()
                .all(|variant| variant.sql_text.contains("WITH RECURSIVE heads AS MATERIALIZED")),
            cte,
            "{call:?}"
        );
    }
}

#[test]
fn local_helper_results_compose_literal_arguments_and_typeof_guards() {
    let calls = caller_calls(&run("local-builder-helpers"));
    let expect = [
        (29, "SELECT id FROM walk w"),
        (60, "GROUP BY w.id ORDER BY w.id"),
        (96, "COALESCE(n.removed_at IS NULL"),
        (108, "EXISTS (SELECT id FROM nodes WHERE id = $1)"),
    ];
    for (line, part) in expect {
        let call = calls.iter().find(|call| call.line == line).expect("call");
        assert_eq!(call.kind, EmbeddedSqlKind::Composed, "{call:?}");
        assert!(
            call.sql_text.as_deref().is_some_and(|sql| sql.contains(part)),
            "line {line}: {call:?}"
        );
    }

    let repeated = calls.iter().find(|call| call.line == 70).expect("repeated");
    assert_eq!(repeated.variants.len(), 8, "{repeated:?}");
    assert!(
        repeated
            .variants
            .iter()
            .any(|variant| variant.sql_text.contains("n.id > $1 AND EXISTS")),
        "mutation before the helper stays in order: {repeated:?}"
    );
}

#[test]
fn unproven_mutation_helpers_stay_dynamic_and_late_appends_do_not_rewrite_queries() {
    let calls = caller_calls(&run("local-builder-honesty"));
    for line in [24, 32, 39, 48, 61] {
        let call = calls.iter().find(|call| call.line == line).expect("call");
        assert_eq!(call.kind, EmbeddedSqlKind::Dynamic, "line {line}: {call:?}");
        assert!(
            call.variants.is_empty(),
            "line {line} must not keep an unproven helper text: {call:?}"
        );
    }
    let append_after = calls.iter().find(|call| call.line == 66).expect("append after");
    assert_eq!(append_after.kind, EmbeddedSqlKind::ImmutableLocal);
    assert_eq!(
        append_after.sql_text.as_deref(),
        Some("SELECT n.id FROM nodes n WHERE n.id = $1")
    );
}

#[test]
fn imported_typeof_unions_resolve_only_the_proven_scalar_arm() {
    let calls = caller_calls(&run("imported-typeof-builder-union"));
    let proven = calls.iter().find(|call| call.line == 14).expect("proven");
    assert_eq!(proven.kind, EmbeddedSqlKind::Composed, "{proven:?}");
    assert!(
        proven.sql_text.as_deref().is_some_and(|sql| {
            sql.contains("LEFT JOIN LATERAL") && sql.contains("k.root_id = $2")
        }),
        "{proven:?}"
    );

    for line in [18, 30] {
        let call = calls.iter().find(|call| call.line == line).expect("call");
        assert_eq!(call.kind, EmbeddedSqlKind::Dynamic, "line {line}: {call:?}");
        assert!(
            call.sql_text
                .as_deref()
                .is_none_or(|sql| !sql.contains("LEFT JOIN LATERAL")),
            "line {line}: {call:?}"
        );
    }
}

#[test]
fn imported_nullish_option_defaults_stay_bound_inside_composed_helpers() {
    let calls = caller_calls(&run("imported-nullish-options"));
    let call = calls.iter().find(|call| call.line == 10).expect("call");
    assert_eq!(call.kind, EmbeddedSqlKind::Composed, "{call:?}");
    let sql = call.sql_text.as_deref().expect("sql");
    assert!(sql.contains("WITH recent"), "{call:?}");
    assert!(sql.contains("post_type::text = $"), "{call:?}");
}
