use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn domain_cast_cascade_removes_only_bound_expressions() {
    let sql = include_str!(
        "../../../test-cases/rules/postgres-column-check-constraints/fixture/domain-cast-cascade/schema.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let items = state.relation("public", "items").unwrap();

    assert!(
        items.coverage.all_proven(),
        "{:#?}",
        state.opaque_statements
    );
    assert_eq!(
        items.check_constraints.keys().collect::<Vec<_>>(),
        ["retained_count_nonnegative"]
    );
    assert_eq!(items.indexes.keys().collect::<Vec<_>>(), ["items_id_idx"]);
    assert_eq!(items.columns[1].default_expression, None);
    assert_eq!(items.columns[2].default_expression.as_deref(), Some("0"));
}

#[test]
fn declaration_bindings_follow_alter_and_table_copies() {
    let sql = include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/domain_cast_cascade_copies.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    for table in ["items", "item_children", "item_copies", "item_plain"] {
        let items = state.relation("public", table).unwrap();
        assert!(items.coverage.all_proven(), "{table}: {:?}", items.coverage);
        assert!(items.check_constraints.is_empty(), "{table}");
        assert_eq!(items.columns[2].default_expression, None, "{table}");
        assert_eq!(items.columns[3].default_expression, None, "{table}");
        let replaced = matches!(table, "items" | "item_children").then_some("0");
        assert_eq!(
            items.columns[1].default_expression.as_deref(),
            replaced,
            "{table}"
        );
    }
    assert!(state
        .relation("public", "item_copies")
        .unwrap()
        .indexes
        .is_empty());
}

#[test]
fn domain_casts_use_only_proven_schema_type_inventories() {
    let sql = include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/domain_cast_type_inventory.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);

    let original = state.relation("public", "existing_items").unwrap();
    assert!(original.coverage.columns.is_proven());
    assert_eq!(original.columns[0].name, "original_id");

    let seed = state.relation("public", "seed_items").unwrap();
    assert_eq!(seed.check_constraints.len(), 2);
    for check in seed.check_constraints.values() {
        let report = serde_json::to_value(check).unwrap();
        assert_eq!(report["domain_casts"]["item_id"], "public.item_id");
    }

    for (table, expected) in [
        ("conditional_cast", None),
        ("optional_cast", None),
        ("rolled_back_cast", None),
        ("opaque_cast", None),
        ("extension_cast", None),
        ("composite_cast", None),
        ("range_cast", None),
        ("procedure_cast", None),
        ("function_cast", None),
        ("trigger_cast", None),
        ("plain_view_cast", Some("public.item_id")),
        ("materialized_cast", None),
        ("overload_cast", None),
        ("overload_select_cast", None),
        ("overload_ctas_cast", None),
        ("skipped_overload_query_cast", Some("public.item_id")),
        ("floor_overload_cast", None),
        ("unnest_overload_cast", None),
        ("domain_check_unnest_cast", None),
        ("ceil_default_cast", None),
        ("substr_check_cast", None),
        ("not_valid_cast", Some("public.item_id")),
        ("validated_cast", None),
        ("before_review_cast", Some("public.item_id")),
        ("after_review_cast", None),
        ("repeat_review_cast", Some("public.item_id")),
        ("inline_check_cast", None),
        ("role_query_cast", None),
        ("uncertain_view_cast", None),
        ("skipped_default_cast", Some("public.item_id")),
        ("added_default_cast", None),
        ("skipped_query_cast", Some("public.item_id")),
        ("guarded_query_cast", Some("public.item_id")),
        ("executed_query_cast", None),
        ("moved_view_cast", None),
        ("renamed_view_cast", None),
        ("role_cast", None),
        ("role_range_cast", None),
        ("row_type_cast", None),
        ("view_type_cast", None),
        ("fresh_cast", Some("public.item_id")),
        ("creation_path_cast", None),
        ("unparsed_cast", None),
        ("committed_cast", Some("public.item_id")),
    ] {
        let relation = state.relation("public", table).unwrap();
        let check = relation.check_constraints.values().next().unwrap();
        let report = serde_json::to_value(check).unwrap();
        assert_eq!(
            report["domain_casts"]["item_id"].as_str(),
            expected,
            "{table}"
        );
        if expected.is_none() {
            assert!(report.get("domain_casts").is_none(), "{table}: {report}");
        }
    }
}

#[test]
fn fast_default_can_install_a_type_before_the_check_binds() {
    let facts = extract_migration_facts(include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/domain_cast_fast_default.sql"
    ));
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let relation = state.relation("public", "additions").unwrap();
    assert!(relation.check_constraints.contains_key("positive_id"));
}

#[test]
fn check_calls_require_an_exact_builtin_and_safe_arguments() {
    let sql = include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/domain_cast_check_calls.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let child = state.relation("public", "children").unwrap();
    assert!(child.check_constraints["inherited_length"].validated);
    for (table, expected) in [
        ("direct_cast", Some("public.item_id")),
        ("inherited_cast", Some("public.item_id")),
        ("nested_cast", None),
        ("converted_cast", None),
        ("overloaded_cast", None),
        ("sibling_cast", None),
        ("sibling_domain_cast", None),
        ("row_cast", None),
        ("changed_cast", None),
        ("inline_text_cast", Some("public.item_id")),
        ("operator_cast", None),
        ("unknown_cast", None),
    ] {
        let relation = state.relation("public", table).unwrap();
        let check = relation.check_constraints.values().next().unwrap();
        let report = serde_json::to_value(check).unwrap();
        assert_eq!(
            report["domain_casts"]["item_id"].as_str(),
            expected,
            "{table}"
        );
    }
}

#[test]
fn unsettled_conditional_ctas_preserves_type_inventory_opacity() {
    let sql = include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/domain_cast_unsettled_ctas.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    for (table, expected) in [
        ("unsettled_qualified_skip_cast", Some("public.item_id")),
        ("unsettled_unqualified_ctas_cast", None),
        ("unsettled_temp_ctas_cast", None),
        ("unsettled_new_ctas_cast", None),
        ("unsettled_dynamic_ctas_cast", None),
    ] {
        let relation = state.relation("public", table).unwrap();
        let check = relation.check_constraints.values().next().unwrap();
        let report = serde_json::to_value(check).unwrap();
        assert_eq!(
            report["domain_casts"]["item_id"].as_str(),
            expected,
            "{table}: {report}"
        );
    }
}

#[test]
fn deferred_cascade_keeps_unproven_checks_without_counting_them_as_proof() {
    let sql = include_str!(
        "../../../test-cases/rules/postgres-column-check-constraints/fixture/deferred-cascade/schema.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    for table in ["via_op_items", "via_cast_items"] {
        let relation = state.relation("public", table).unwrap();
        assert!(
            relation.coverage.constraints.allows_only_removal(),
            "{table}"
        );
        assert!(relation.coverage.primary_key_proven());
        assert_eq!(relation.check_constraints.len(), 2);
        for check in relation.check_constraints.values() {
            assert_eq!(
                check.is_proven(&relation.coverage),
                check.definition.contains("other_count"),
                "{table}"
            );
        }
    }
}

#[test]
fn untracked_cascades_limit_uncertainty_to_possible_dependents() {
    let sql = include_str!(
        "../../../test-cases/rules/postgres-materialized-view-shape/fixture/operator-cascade/schema.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let ordinary = state.relation("public", "ordinary").unwrap();
    assert!(!ordinary.coverage.indexes.is_proven());
    let summary = state.relation("public", "summary").unwrap();
    assert!(!summary.coverage.indexes.is_proven());
    assert!(summary.indexes.contains_key("summary_partial"));
    assert!(state
        .relation("public", "control")
        .unwrap()
        .coverage
        .indexes
        .is_proven());

    let sql = include_str!(
        "../../../test-cases/rules/postgres-required-comments/fixture/array-cascade/schema.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let items = state.relation("app", "items").unwrap();
    assert!(!items.coverage.columns.is_proven());
    assert_eq!(items.columns[0].name, "details");
    assert!(state
        .relation("app", "control")
        .unwrap()
        .coverage
        .columns
        .is_proven());
}

#[test]
fn ordinary_operator_dependencies_share_cascade_uncertainty() {
    let sql = include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/ordinary_operator_dependents.sql"
    );
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let control = state.relation("public", "numeric_items").unwrap();
    assert!(
        control.coverage.all_proven(),
        "{:?}",
        state.opaque_statements
    );
    let checks = state.relation("public", "only_checks").unwrap();
    assert!(checks.coverage.constraints.allows_only_removal());
    assert!(checks.coverage.primary_key_proven());
    let items = state.relation("public", "token_items").unwrap();
    assert!(!items.coverage.columns.is_proven());
    assert!(!items.coverage.primary_key_proven());
    assert!(!items.coverage.rls.is_proven());
    assert!(!items.coverage.triggers.is_proven());
    assert!(items
        .check_constraints
        .values()
        .any(|check| !check.is_proven(&items.coverage)));
    assert!(!state
        .relation("public", "token_parts")
        .unwrap()
        .coverage
        .partitions
        .is_proven());
}

#[test]
fn arithmetic_uses_the_check_declaration_search_path() {
    let facts = extract_migration_facts(include_str!(
        "../../../fixtures/postgres/schema-state/edge-cases/operator_binding_path.sql"
    ));
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    for (table, expected) in [("builtin_math", true), ("shadow_math", false)] {
        let relation = state.relation("public", table).unwrap();
        let check = relation.check_constraints.values().next().unwrap();
        assert_eq!(check.is_proven(&relation.coverage), expected, "{table}");
    }
}

#[test]
fn rebound_and_guarded_operators() {
    let facts = extract_migration_facts(include_str!(
        "../../../test-cases/rules/postgres-column-check-constraints/fixture/operator-rebind/schema.sql"
    ));
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let proven = |table| {
        let relation = state.relation("public", table).unwrap();
        relation
            .check_constraints
            .values()
            .next()
            .unwrap()
            .is_proven(&relation.coverage)
    };
    assert_eq!((proven("items"), proven("guarded")), (false, true));
}
