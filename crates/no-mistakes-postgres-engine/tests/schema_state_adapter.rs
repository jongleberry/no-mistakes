use no_mistakes_postgres_engine::{
    CatalogCoverage, GeneratedKind, RelationKind, ResolvedArbiter, SchemaCatalog, SchemaState,
};
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::{Path, PathBuf};

#[path = "schema_state_adapter/review_safety.rs"]
mod review_safety;

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-state")
        .join(name)
}

fn load_state(name: &str, rels: &[&str]) -> SchemaState {
    let dir = fixture_dir(name);
    let loaded: Vec<_> = rels
        .iter()
        .map(|rel| {
            let text = std::fs::read_to_string(dir.join(rel)).unwrap();
            let mut facts = extract_migration_facts(&text);
            facts.set_path(PathBuf::from(rel));
            ((*rel).to_string(), facts)
        })
        .collect();
    let refs: Vec<(&str, &_)> = loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn migration_order_snapshot_pins_number_aware_cmp_sql_rel() {
    // Pass unpadded numeric filenames out of order so the snapshot pins cmp_sql_rel:
    // 1_init.sql -> 2_add_columns.sql -> 10_indexes.sql -> sub/2_child.sql -> sub/10_child_fk.sql.
    let state = load_state(
        "ordered-migrations",
        &[
            "sub/10_child_fk.sql",
            "10_indexes.sql",
            "2_add_columns.sql",
            "sub/2_child.sql",
            "1_init.sql",
        ],
    );
    let mut summary = serde_json::json!({
        "migrationOrder": state.migration_order,
        "relations": state.relations.iter().map(|((schema, name), rel)| {
            serde_json::json!({
                "schema": schema,
                "name": name,
                "provenance": rel.provenance,
                "columns": rel.columns.iter().map(|c| serde_json::json!({
                    "name": c.name,
                    "dataType": c.data_type,
                    "nullable": c.nullable,
                    "provenance": c.provenance,
                })).collect::<Vec<_>>(),
                "indexes": rel.indexes.keys().collect::<Vec<_>>(),
                "foreignKeys": rel.foreign_keys.keys().collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>(),
    });
    summary.sort_all_objects();
    insta::assert_snapshot!(
        "migration_order_number_aware",
        serde_json::to_string_pretty(&summary).unwrap()
    );
}

#[test]
fn schema_state_adapts_into_schema_catalog() {
    let state = load_state("pg-dump-baseline", &["schema.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("app_diff")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    assert_eq!(catalog.declared_schema(), Some("app_diff"));

    let accounts = catalog.table("accounts").unwrap();
    assert_eq!(accounts.relation_kind, RelationKind::Table);
    assert_eq!(accounts.comment.as_deref(), Some("Application accounts"));
    assert_eq!(accounts.primary_key, Some(vec!["id".to_string()]));
    assert_eq!(accounts.columns.len(), 8);
    assert_eq!(accounts.columns[0].ordinal_position, 1);
    assert_eq!(accounts.columns[0].data_type, "integer");
    assert_eq!(accounts.columns[7].generated, Some(GeneratedKind::Stored));
    assert_eq!(accounts.unique_constraints.len(), 1);
    assert_eq!(accounts.check_constraints.len(), 1);

    let orders = catalog.relation("app_diff.orders").unwrap();
    assert_eq!(orders.columns[0].identity.as_deref(), Some("d"));
    assert_eq!(orders.columns[4].name, "Order Note");
    assert_eq!(orders.foreign_keys.len(), 1);
    assert_eq!(orders.foreign_keys[0].referenced_table, "accounts");
    assert_eq!(orders.foreign_keys[0].on_delete, "cascade");
    assert_eq!(orders.indexes.len(), 4);

    // Multi-schema projection with schema=None preserves schema qualification for non-public.
    let multi = SchemaCatalog::from_schema_state(&state, None).unwrap();
    assert!(multi.table("app_diff.accounts").is_some());
    assert!(multi.table("app_diff.orders").is_some());

    // Reserved keywords, mixed-case identifiers, partitions, and inheritance adapt cleanly.
    let edges = load_state("edge-cases", &["02_types_and_alter_variants.sql"]);
    let edge_catalog = SchemaCatalog::from_schema_state(&edges, Some("public")).unwrap();
    let parent = edge_catalog.table("parent_part").unwrap();
    assert_eq!(parent.relation_kind, RelationKind::PartitionedTable);
    let child = edge_catalog.table("child_part").unwrap();
    assert_eq!(child.partition_of.as_deref(), Some("parent_part"));
    let inherited = edge_catalog.table("child_inherit").unwrap();
    assert_eq!(inherited.inherited_from, vec!["type_showcase"]);
    let quoted = edge_catalog.table("\"Order\"").unwrap();
    assert_eq!(quoted.unique_constraints[0].columns, vec!["\"user\""]);
    for key in [r#""left""#, "email"] {
        let no_mistakes_postgres_engine::ResolvedArbiter::Exact(resolved) =
            edge_catalog.resolve_columns("quote_keys", &[key.to_string()], None)
        else {
            panic!("expected matching index for quote_keys.{key}");
        };
        assert_eq!(resolved.keys[0].expression, key);
    }
    assert_eq!(edge_catalog.coverage(), CatalogCoverage::Partial);
}

#[test]
fn adapter_resolves_partial_index_with_equivalent_predicate() {
    let state = load_state("adapter-coverage", &["partial_index_predicate.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let target = ["email".to_string()];
    let equivalent =
        "(amount + 1)::bigint > (quota + 2) AND tenant_id = 7 AND (enabled OR visible)";
    let ResolvedArbiter::Exact(index) =
        catalog.resolve_columns("accounts", &target, Some(equivalent))
    else {
        panic!(
            "expected partial index to resolve for the equivalent predicate: {:?}",
            catalog.table("accounts").unwrap().indexes
        );
    };
    assert_eq!(index.name, "accounts_active_email_key");

    for different in [
        "amount + 1::bigint > (quota + 2) AND tenant_id = 7 AND (enabled OR visible)",
        "(amount + 1)::bigint > (quota + 2) AND tenant_id = 7 AND enabled OR visible",
    ] {
        assert_eq!(
            catalog.resolve_columns("accounts", &target, Some(different)),
            ResolvedArbiter::Unresolved,
            "unexpected match for {different}"
        );
    }
}

#[test]
fn adapter_preserves_generated_column_storage() {
    let state = load_state("edge-cases", &["generated_storage.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let table = catalog.table("generated_storage").unwrap();
    let generated = table
        .columns
        .iter()
        .map(|column| (column.name.as_str(), column.generated))
        .collect::<Vec<_>>();
    assert_eq!(
        generated,
        [
            ("input", None),
            ("explicit_virtual", Some(GeneratedKind::Virtual)),
            ("default_virtual", Some(GeneratedKind::Virtual)),
            ("explicit_stored", Some(GeneratedKind::Stored)),
            ("added_default", Some(GeneratedKind::Virtual)),
        ]
    );
}

#[test]
fn adapter_marks_catalog_partial_when_schema_state_has_unknown_coverage() {
    let known = load_state("coverage-poisoning", &["01_known_target.sql"]);
    let known_catalog = SchemaCatalog::from_schema_state(&known, Some("public")).unwrap();
    assert_eq!(known_catalog.coverage(), CatalogCoverage::Partial);

    let unknown = load_state(
        "coverage-poisoning",
        &["01_known_target.sql", "02_unknown_target.sql"],
    );
    let unknown_catalog = SchemaCatalog::from_schema_state(&unknown, Some("public")).unwrap();
    assert_eq!(unknown_catalog.coverage(), CatalogCoverage::Partial);

    // Multi-schema (schema=None) foreign keys use the target table's catalog key.
    let multi_state = load_state("edge-cases", &["03_review_regressions.sql"]);
    let multi_catalog = SchemaCatalog::from_schema_state(&multi_state, None).unwrap();
    let audit_orders = multi_catalog.table("audit.orders").unwrap();
    assert_eq!(
        audit_orders.foreign_keys[0].referenced_table,
        "audit.accounts"
    );
    assert_eq!(
        multi_catalog
            .relation(&audit_orders.foreign_keys[0].referenced_table)
            .unwrap()
            .name,
        "audit.accounts"
    );

    // Deferrable unique constraint adapts as non-immediate index (not usable as ON CONFLICT arbiter).
    let defer_state = load_state("edge-cases", &["06_review_round2.sql"]);
    let defer_catalog = SchemaCatalog::from_schema_state(&defer_state, Some("public")).unwrap();
    let defer_tbl = defer_catalog.table("defer_tbl").unwrap();
    let defer_idx = defer_tbl
        .indexes
        .iter()
        .find(|idx| idx.name == "defer_tbl_code_key")
        .unwrap();
    assert!(!defer_idx.immediate);
}

#[test]
fn round3_regressions_desc_nulls_fks_partitions_cascade_and_pg_temp() {
    use no_mistakes_postgres_sql::SchemaCoverageCategory as Cat;
    let state = load_state("edge-cases", &["07_review_round3.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();

    // 1. DESC index defaults nulls_first to true; explicit NULLS LAST stays false.
    let sort_rel = state.relation("public", "sort_tbl").unwrap();
    let desc_key = &sort_rel.indexes["sort_tbl_desc_idx"].keys[0];
    assert!(desc_key.descending && desc_key.nulls_first);
    let desc_last_key = &sort_rel.indexes["sort_tbl_desc_last_idx"].keys[0];
    assert!(desc_last_key.descending && !desc_last_key.nulls_first);
    let no_mistakes_postgres_engine::ResolvedArbiter::Exact(resolved_desc) =
        catalog.resolve_columns("sort_tbl", &["created_at".to_string()], None)
    else {
        panic!("expected exact canonical index for sort_tbl.created_at");
    };
    assert!(!resolved_desc.keys[0].ascending && resolved_desc.keys[0].nulls_first);
    let no_mistakes_postgres_engine::ResolvedArbiter::Exact(resolved_last) =
        catalog.resolve_columns("sort_tbl", &["updated_at".to_string()], None)
    else {
        panic!("expected exact canonical index for sort_tbl.updated_at");
    };
    assert!(!resolved_last.keys[0].ascending && !resolved_last.keys[0].nulls_first);

    // 2. Unnamed foreign keys on the same column get distinct names.
    let fk_multi = state.relation("public", "fk_multi").unwrap();
    assert_eq!(fk_multi.foreign_keys.len(), 2);
    assert!(fk_multi.foreign_keys.contains_key("fk_multi_pid_fkey"));
    assert!(fk_multi.foreign_keys.contains_key("fk_multi_pid_fkey1"));

    // 3. Partition inherits parent's unknown Triggers coverage; ordinary INHERITS does not.
    assert!(!state
        .coverage("public", "trig_part_child", Cat::Triggers)
        .unwrap()
        .is_proven());
    assert!(state
        .coverage("public", "trig_inh_child", Cat::Triggers)
        .unwrap()
        .is_proven());

    // 4. DROP INDEX CASCADE marks referencing table's Constraints unknown.
    assert!(!state
        .coverage("public", "drop_idx_child", Cat::Constraints)
        .unwrap()
        .is_proven());

    // 5. Explicit search_path (public, pg_temp) drops public.shadow_tbl, not temp.
    assert!(state.relation("public", "shadow_tbl").is_none());

    let promoted = state.relation("public", "pk_using_idx").unwrap();
    assert!(promoted.coverage.all_proven());
    assert!(!promoted.columns[0].nullable);
    assert!(promoted.indexes["pk_using_idx_pkey"].constraint_backed);
    assert!(!promoted.indexes.contains_key("pk_using_idx_u"));

    // 7 & 8. Non-literal set_config scope and DROP SEQUENCE CASCADE mark coverage unknown.
    let opaque = load_state("edge-cases", &["08_review_round3_opaque.sql"]);
    assert!(opaque.relation("public", "after_nonlit_cfg").is_none());
    assert!(opaque
        .relation("wrong_nonlit", "after_nonlit_cfg")
        .is_none());
    assert!(!opaque
        .coverage("public", "before_nonlit_cfg", Cat::Columns)
        .unwrap()
        .is_proven());
    assert!(!opaque
        .coverage("public", "seq_drop_tbl", Cat::Columns)
        .unwrap()
        .is_proven());
}

#[test]
fn dropped_primary_key_cannot_prove_uniqueness() {
    let state = load_state("coverage-poisoning", &["03_dropped_primary_key.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    let id = ["id".to_string()];
    assert!(!catalog.columns_pin_one_row("stale_key", &id));
    assert!(catalog.columns_pin_one_row("proven_key", &id));
}

#[test]
fn unknown_enum_mutation_withholds_only_the_affected_value_lists() {
    let state = load_state("edge-cases", &["review_enum_scope.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, None).unwrap();
    assert!(catalog.enum_type("enum_review.status").is_none());
    assert!(catalog.enum_type("unchanged_status").is_some());
}

#[test]
fn conditional_enum_mutations_withhold_selected_enums_from_the_catalog() {
    let state = load_state("edge-cases", &["review_conditional_enum.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, None).unwrap();
    assert!(catalog.enum_type("public.status").is_none());
    assert!(catalog.enum_type("public.maybe_dropped_status").is_none());
    assert!(catalog.enum_type("enum_review.status").is_some());
}

#[test]
fn an_untracked_function_cascade_withholds_generated_key_evidence() {
    let state = load_state("edge-cases", &["review_optional_routine_cascades.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("forgotten")).unwrap();
    assert!(!catalog.columns_pin_one_row("generated_ids", &["id".into()]));
}

#[test]
fn unknown_argument_type_only_withholds_candidate_routine_signatures() {
    let state = load_state("edge-cases", &["qualified_routine_unknown_path.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let mut signatures = catalog
        .functions()
        .filter(|function| function.name == "check_status");
    assert!(signatures
        .next()
        .and_then(|function| function.signature.as_deref())
        .is_some_and(|signature| signature.contains("integer")));
    assert!(signatures.next().is_none());
}

#[test]
fn partition_and_inheritance_edges_follow_ddl() {
    let state = load_state("edge-cases", &["partition_coverage_edges.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert!(catalog
        .logical_tables()
        .any(|table| table.name == "detached_child"));
    assert!(catalog
        .table("detached_child")
        .unwrap()
        .partition_of
        .is_none());
    assert_eq!(catalog.has_descendants("partition_parent"), Some(false));
    assert_eq!(catalog.has_descendants("inheritance_parent"), Some(true));
    assert!(state.relation("public", "dropped_parent").is_none());
    assert!(state.relation("public", "dropped_partition").is_none());

    let proven_state = load_state("ordered-migrations", &["1_init.sql"]);
    let proven = SchemaCatalog::from_schema_state(&proven_state, Some("public")).unwrap();
    assert_eq!(proven.has_descendants("accounts"), Some(false));
}

#[test]
fn adapter_preserves_always_identity_storage_code() {
    let state = load_state("edge-cases", &["coverage_sequence_ownership.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("seq_scope")).unwrap();
    let table = catalog.table("explicit_identity").unwrap();
    assert_eq!(table.columns[0].name, "id");
    assert_eq!(table.columns[0].identity.as_deref(), Some("a"));
}

#[test]
fn view_catalog_uses_declared_output_aliases_and_withholds_stale_definitions() {
    let state = load_state("ddl-view-shape", &["views.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for view in ["aliased_view", "sorted_alias_view"] {
        assert_eq!(
            catalog.view_column_layout(view).as_deref().unwrap(),
            [String::from("ExternalId"), String::from("label")]
        );
    }
    assert_eq!(
        catalog
            .view_column_layout("expression_alias_view")
            .as_deref()
            .unwrap(),
        [String::from("value")]
    );
    assert!(catalog.try_view_query("sorted_alias_view").is_ok());
    for view in ["affected_view", "complex_view"] {
        assert!(state.relation("public", view).is_some(), "{view}");
        assert!(catalog.view_query(view).is_none(), "{view}");
    }
    assert_eq!(
        catalog
            .view_column_layout("unaffected_view")
            .as_deref()
            .unwrap(),
        [String::from("label")]
    );
}

#[test]
fn drop_function_cascade_removes_views_using_it_as_a_table() {
    let state = load_state("ddl-view-shape", &["views.sql"]);
    for view in [
        "function_view",
        "lateral_function_view",
        "nested_function_view",
    ] {
        assert!(state.relation("public", view).is_none(), "{view}");
    }
    assert!(state.relation("public", "aliased_view").is_some());
}

#[test]
fn replayed_view_queries_use_creation_bindings() {
    let state = load_state("ddl-view-bindings", &["1_creation_bindings.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let query = catalog.try_view_query("record_view").unwrap();
    assert_eq!(query.to_string(), "SELECT id FROM archive.records");
    let id = [String::from("id")];
    assert!(catalog.columns_pin_one_row("records", &id));
    assert!(!catalog.columns_pin_one_row("archive.records", &id));

    let cte = catalog.try_view_query("cte_view").unwrap();
    assert_eq!(
        cte.to_string(),
        "WITH local_records AS (SELECT id FROM archive.records) SELECT id FROM local_records"
    );
    assert!(state.relation("public", "shadowed_view").is_some());
    assert!(catalog.view_query("shadowed_view").is_none());
    assert!(catalog.view_query("unqualified_table_view").is_none());
    assert_eq!(
        catalog
            .try_view_query("qualified_table_view")
            .unwrap()
            .to_string(),
        "SELECT id FROM archive.records"
    );
}

#[test]
fn skipped_search_path_mutations_only_withhold_affected_views() {
    let state = load_state(
        "ddl-view-bindings",
        &["1_creation_bindings.sql", "2_unknown_mutations.sql"],
    );
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for name in [
        "removed_by_unknown_path",
        "cascade_root",
        "cascade_child",
        "cascade_leaf",
        "possibly_replaced",
    ] {
        assert!(state.relation("public", name).is_some(), "{name}");
        assert!(catalog.view_query(name).is_none(), "{name}");
    }
    assert!(catalog.view_query("surviving_control").is_some());
    assert!(catalog.view_query("record_view").is_some());
}

#[test]
fn cascading_view_drop_withholds_policies_referencing_the_removed_view() {
    let state = load_state("ddl-view-bindings", &["3_policy_cascade.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert!(state.relation("public", "policy_source_view").is_none());
    assert!(catalog.table("policy_target").is_some());
    assert!(catalog.relation_row_security("policy_target").is_none());
}

#[test]
fn an_unqualified_view_call_cannot_borrow_the_visible_catalogs_function() {
    let state = load_state("ddl-view-bindings", &["4_routine_bindings.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert!(state.relation("public", "unqualified_call").is_some());
    assert!(catalog.view_query("unqualified_call").is_none());
    assert!(catalog
        .try_view_query("qualified_call")
        .unwrap()
        .to_string()
        .contains("routine_archive.different_count(1)"));
}

#[test]
fn views_inheriting_temporary_sources_expire_at_the_file_boundary() {
    let state = load_state("ddl-view-bindings", &["5_inferred_temp_views.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    for name in ["inferred_temporary", "inferred_twice"] {
        assert!(state.relation("public", name).is_none(), "{name}");
        assert!(state.relation("pg_temp", name).is_none(), "{name}");
        assert!(catalog.view_query(name).is_none(), "{name}");
    }
    assert!(catalog.view_query("durable_view").is_some());
    assert_eq!(
        state.relation("public", "session_source").unwrap().columns[0].name,
        "persistent_id"
    );
}

#[test]
fn attaching_a_subtree_keeps_trigger_modes_and_clones_new_parent_triggers() {
    use no_mistakes_postgres_sql::SchemaTriggerMode::{Disabled, Origin, Replica};

    let state = load_state("ddl-policy-triggers", &["14_attach_trigger_subtree.sql"]);
    let middle = state.relation("public", "attach_middle").unwrap();
    let leaf = state.relation("public", "attach_leaf").unwrap();
    assert_eq!(middle.triggers["existing"].mode, Origin);
    assert_eq!(leaf.triggers["existing"].mode, Replica);
    for relation in [middle, leaf] {
        assert_eq!(relation.triggers["outer_only"].mode, Disabled);
        assert!(relation.coverage.triggers.is_proven());
    }
}

#[test]
fn renaming_a_relation_withholds_an_affected_policy_query() {
    let state = load_state("ddl-policy-triggers", &["15_policy_relation_rename.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert!(catalog.table("policy_source_renamed").is_some());
    assert!(catalog
        .relation_row_security("policy_rename_target")
        .is_none());
    assert!(catalog
        .relation_row_security("policy_rename_control")
        .is_some());
}

#[test]
fn unicode_trigger_identifiers_and_postgres_numeric_argument_spelling_survive_projection() {
    let state = load_state(
        "ddl-policy-triggers",
        &["16_unicode_and_numeric_arguments.sql"],
    );
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let trigger = &catalog.table("rémunération").unwrap().triggers[0];
    assert_eq!(trigger.name, "\"évolution\"");
    assert_eq!(trigger.update_columns, ["état"]);
    assert_eq!(
        trigger.arguments,
        ["42", "00042.0", "002147483648", "00042"]
    );
}

#[path = "schema_state_adapter/wildcards.rs"]
mod wildcards;
