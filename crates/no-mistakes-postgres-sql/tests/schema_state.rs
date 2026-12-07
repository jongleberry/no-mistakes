#[path = "schema_state/alter_events.rs"]
mod alter_events;
#[path = "schema_state/alter_evidence.rs"]
mod alter_evidence;
#[path = "schema_state/index_lineage.rs"]
mod index_lineage;
#[path = "schema_state/inherited_alter.rs"]
mod inherited_alter;
#[path = "schema_state/partition_dependencies.rs"]
mod partition_dependencies;
#[path = "schema_state/partition_index_review.rs"]
mod partition_index_review;
use no_mistakes_postgres_sql::{
    extract_migration_facts, CategoryCoverage, SchemaCoverageCategory, SchemaIdentityKind,
    SchemaState,
};
use std::path::{Path, PathBuf};

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-state")
        .join(name)
}

fn load_sql_files(
    dir: &Path,
    rels: &[&str],
) -> Vec<(String, no_mistakes_postgres_sql::SqlSchemaFileFacts)> {
    rels.iter()
        .map(|rel| {
            let text = std::fs::read_to_string(dir.join(rel)).unwrap();
            let mut facts = extract_migration_facts(&text);
            facts.set_path(PathBuf::from(rel));
            ((*rel).to_string(), facts)
        })
        .collect()
}

#[test]
fn migration_generated_columns_preserve_storage() {
    use no_mistakes_postgres_sql::SchemaGeneratedKind::{Stored, Virtual};

    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["generated_storage.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let relation = state.relation("public", "generated_storage").unwrap();
    let actual: Vec<_> = relation.columns.iter().map(|c| c.generated).collect();
    assert_eq!(
        actual,
        vec![
            None,
            Some(Virtual),
            Some(Virtual),
            Some(Stored),
            Some(Virtual)
        ]
    );
}

#[test]
fn static_execute_schema_definitions_keep_migration_lines() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["dynamic_provenance.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let relation = state.relation("public", "dynamic_provenance").unwrap();
    assert_eq!(relation.provenance.line, 5);
    assert_eq!(relation.columns[0].provenance.line, 6);
    assert_eq!(relation.primary_key.as_ref().unwrap().provenance.line, 6);
    assert_eq!(relation.columns[1].provenance.line, 8);
    assert_eq!(
        relation.unique_constraints["dynamic_provenance_code_key"]
            .provenance
            .line,
        8
    );
    assert_eq!(
        relation.check_constraints["nonempty_code"].provenance.line,
        9
    );
}

#[test]
fn replays_migrations_in_cmp_sql_rel_order_with_provenance() {
    let dir = fixture_dir("ordered-migrations");
    // Deliberately pass files in scrambled order to prove cmp_sql_rel sorts them.
    let loaded = load_sql_files(
        &dir,
        &[
            "sub/10_child_fk.sql",
            "10_indexes.sql",
            "2_add_columns.sql",
            "sub/2_child.sql",
            "1_init.sql",
        ],
    );
    let refs: Vec<(&str, &_)> = loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let state = SchemaState::from_named_files(&refs);
    assert_eq!(
        state.migration_order,
        vec![
            "1_init.sql",
            "2_add_columns.sql",
            "10_indexes.sql",
            "sub/2_child.sql",
            "sub/10_child_fk.sql",
        ]
    );
    let accounts = state.relation("public", "accounts").unwrap();
    assert_eq!(accounts.provenance.file, "1_init.sql");
    assert_eq!(accounts.provenance.line, 1);
    assert_eq!(
        accounts
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        vec!["id", "email", "display_name", "created_at"]
    );
    assert_eq!(accounts.columns[2].provenance.file, "2_add_columns.sql");
    assert_eq!(accounts.columns[2].provenance.line, 1);
    assert_eq!(
        accounts.comment.as_deref(),
        Some("Primary account directory")
    );
    assert_eq!(
        accounts.comment_provenance.as_ref().unwrap().file,
        "10_indexes.sql"
    );
    assert_eq!(accounts.columns[2].comment.as_deref(), Some("Shown in UI"));
    assert!(accounts.indexes.contains_key("accounts_email_idx"));
    assert!(accounts.indexes.contains_key("accounts_created_idx"));
    let sub_events = state.relation("public", "sub_events").unwrap();
    let fk = sub_events
        .foreign_keys
        .get("sub_events_account_fk")
        .unwrap();
    assert_eq!(fk.referenced_table, "accounts");
    assert_eq!(fk.referenced_columns, vec!["id"]);
    assert_eq!(fk.on_delete, "cascade");
    assert_eq!(fk.provenance.file, "sub/10_child_fk.sql");
}

#[test]
fn per_relation_per_category_coverage_handles_known_and_unknown_targets() {
    let dir = fixture_dir("coverage-poisoning");
    let first_only = load_sql_files(&dir, &["01_known_target.sql"]);
    let refs: Vec<(&str, &_)> = first_only.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let state = SchemaState::from_named_files(&refs);

    // An unmodeled exclusion constraint affects only the target table's relevant categories.
    for cat in [
        SchemaCoverageCategory::Columns,
        SchemaCoverageCategory::Constraints,
        SchemaCoverageCategory::Indexes,
    ] {
        match state.coverage("public", "accounts", cat).unwrap() {
            CategoryCoverage::Unknown { file, line, .. } => {
                assert_eq!(file, "01_known_target.sql");
                assert_eq!(*line, 13);
            }
            CategoryCoverage::Proven => panic!("expected accounts.{cat:?} Unknown"),
        }
    }
    for cat in [
        SchemaCoverageCategory::Triggers,
        SchemaCoverageCategory::Partitions,
        SchemaCoverageCategory::Rls,
    ] {
        assert_eq!(
            state.coverage("public", "accounts", cat),
            Some(&CategoryCoverage::Proven)
        );
    }
    // Sibling relation orders stays completely Proven.
    for cat in SchemaCoverageCategory::ALL {
        assert_eq!(
            state.coverage("public", "orders", cat),
            Some(&CategoryCoverage::Proven)
        );
    }
    assert!(matches!(
        state.coverage("public", "copied", SchemaCoverageCategory::Columns),
        Some(CategoryCoverage::Unknown { file, line: 16, .. }) if file == "01_known_target.sql"
    ));
    for cat in [
        SchemaCoverageCategory::Constraints,
        SchemaCoverageCategory::Indexes,
        SchemaCoverageCategory::Rls,
    ] {
        assert!(proven(&state, "copied", cat));
    }

    // Now replay both files: unknown-target statement in 02_unknown_target.sql poisons
    // every relation defined before line 6, while after_opaque stays Proven.
    let both = load_sql_files(&dir, &["01_known_target.sql", "02_unknown_target.sql"]);
    let refs: Vec<(&str, &_)> = both.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let full = SchemaState::from_named_files(&refs);
    for table in ["orders", "before_opaque"] {
        for cat in SchemaCoverageCategory::ALL {
            match full.coverage("public", table, cat).unwrap() {
                CategoryCoverage::Unknown { file, line, .. } => {
                    assert_eq!(file, "02_unknown_target.sql", "{table}.{cat:?}");
                    assert_eq!(*line, 6, "{table}.{cat:?}");
                }
                CategoryCoverage::Proven => panic!("expected {table}.{cat:?} Unknown"),
            }
        }
    }
    for cat in SchemaCoverageCategory::ALL {
        assert_eq!(
            full.coverage("public", "after_opaque", cat),
            Some(&CategoryCoverage::Proven),
            "after_opaque.{cat:?} must stay Proven"
        );
    }
    // One opaque record per opaque statement, not one per poisoned relation.
    assert_eq!(full.opaque_statements.len(), 2);
}

#[test]
fn pg_dump_schema_only_fixture_parses_cleanly_without_unanalyzable_statements() {
    let dir = fixture_dir("pg-dump-baseline");
    let loaded = load_sql_files(&dir, &["schema.sql"]);
    assert!(
        loaded[0].1.ddl_facts().unanalyzable_statements.is_empty(),
        "unexpected unanalyzable statements: {:#?}",
        loaded[0].1.ddl_facts().unanalyzable_statements
    );
    assert!(loaded[0]
        .1
        .ddl_facts()
        .setting_uses
        .iter()
        .any(|setting| { setting.name == "statement_timeout" && setting.line == 10 }));
    let refs: Vec<(&str, &_)> = loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let state = SchemaState::from_named_files(&refs);
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );

    let accounts = state.relation("app_diff", "accounts").unwrap();
    assert_eq!(accounts.comment.as_deref(), Some("Application accounts"));
    assert_eq!(
        accounts.columns[2].comment.as_deref(),
        Some("Unique login address")
    );
    assert!(
        accounts.columns[0]
            .default_expression
            .as_deref()
            .is_some_and(
                |expr| expr.eq_ignore_ascii_case("nextval('app_diff.accounts_id_seq'::regclass)")
            ),
        "unexpected default expression: {:?}",
        accounts.columns[0].default_expression
    );
    assert_eq!(
        accounts
            .primary_key
            .as_ref()
            .map(|pk| pk.columns.as_slice()),
        Some(&["id".to_string()][..])
    );
    assert!(accounts
        .unique_constraints
        .contains_key("accounts_email_key"));
    assert!(accounts
        .check_constraints
        .contains_key("accounts_balance_check"));

    let seq = state
        .sequences
        .get(&("app_diff".to_string(), "accounts_id_seq".to_string()))
        .unwrap();
    assert_eq!(
        seq.owned_by,
        Some((
            "app_diff".to_string(),
            "accounts".to_string(),
            "id".to_string()
        ))
    );

    let orders = state.relation("app_diff", "orders").unwrap();
    assert_eq!(
        orders.columns[0].identity,
        Some(SchemaIdentityKind::ByDefault)
    );
    assert_eq!(orders.columns[4].name, "Order Note");
    assert!(orders.foreign_keys.contains_key("orders_account_fk"));
    assert!(orders.indexes.contains_key("orders_account_created_idx"));
    assert!(orders.indexes.contains_key("orders_active_unique_idx"));
    assert!(orders.indexes.contains_key("orders_expr_idx"));
    for cat in SchemaCoverageCategory::ALL {
        assert_eq!(accounts.coverage.category(cat), &CategoryCoverage::Proven);
        assert_eq!(orders.coverage.category(cat), &CategoryCoverage::Proven);
    }
}

#[test]
fn handles_search_path_rollback_temp_tables_and_drop_cascade() {
    let dir = fixture_dir("edge-cases");
    let loaded = load_sql_files(&dir, &["01_replay_edges.sql"]);
    let refs: Vec<&no_mistakes_postgres_sql::SqlSchemaFileFacts> =
        loaded.iter().map(|(_, f)| f).collect();
    let state = SchemaState::from_migration_files(&refs);

    // Temp table and rolled-back table and dropped table are absent from persistent state.
    assert!(state.relation("pg_temp", "scratch_work").is_none());
    assert!(state.relation("billing", "rolled_back_table").is_none());
    assert!(state.relation("billing", "temp_drop_me").is_none());

    let invoices = state.relation("billing", "invoices").unwrap();
    assert!(!invoices.indexes.contains_key("invoices_amount_idx"));
    assert!(invoices.indexes.contains_key("invoices_pkey"));
    assert!(invoices.indexes.contains_key("invoices_code_key"));
    assert!(invoices.coverage.all_proven());

    // Table created after RESET search_path lives in public and stays Proven.
    let public_table = state.relation("public", "public_after_reset").unwrap();
    assert!(public_table.coverage.columns.is_proven());
}

#[test]
fn covers_pg_types_alter_categories_inheritance_and_reserved_names() {
    let dir = fixture_dir("edge-cases");
    let loaded = load_sql_files(&dir, &["02_types_and_alter_variants.sql"]);
    let refs: Vec<(&str, &_)> = loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let state = SchemaState::from_named_files(&refs);

    let showcase = state.relation("public", "type_showcase").unwrap();
    let types: Vec<(&str, &str)> = showcase
        .columns
        .iter()
        .map(|c| (c.name.as_str(), c.data_type.as_str()))
        .collect();
    assert!(types.contains(&("id", "smallint")));
    assert!(types.contains(&("c_real", "real")));
    assert!(types.contains(&("c_double", "double precision")));
    assert!(types.contains(&("c_bytea", "bytea")));
    assert!(types.contains(&("c_uuid", "uuid")));
    assert!(types.contains(&("c_json", "json")));
    assert!(types.contains(&("c_jsonb", "jsonb")));
    assert!(types.contains(&("c_date", "date")));
    assert!(types.contains(&("c_time", "time with time zone")));
    assert!(types.contains(&("c_time_plain", "time(3) without time zone")));
    assert!(types.contains(&("c_interval", "interval")));
    assert!(types.contains(&("c_char", "character(4)")));
    assert!(types.contains(&("c_num", "numeric")));
    assert!(types.contains(&("c_num_p", "numeric(10,0)")));
    assert!(types.contains(&("c_matrix", "integer[]")));
    assert!(types.contains(&("c_interval_mod", "interval day to second(3)")));
    assert!(types.contains(&("c_interval_precision", "interval(3)")));
    assert!(types.contains(&("c_custom_quoted", r#""CaseSchema"."Case""Type""#)));
    assert!(types.contains(&("c_float_default", "double precision")));
    assert!(types.contains(&("c_float_low", "real")));
    assert!(types.contains(&("c_float_high", "double precision")));
    assert!(types.contains(&("c_arr", "text[]")));
    assert!(types.contains(&("c_custom", "public.my_domain")));
    assert_eq!(
        showcase.columns[1].identity,
        Some(SchemaIdentityKind::Always)
    );
    assert_eq!(
        showcase.columns[17].identity,
        Some(SchemaIdentityKind::Always)
    );
    assert_eq!(showcase.columns[18].default_expression, None);
    assert!(!showcase.indexes.contains_key("idx_drop_qual"));

    assert!(state.has_descendants("public", "parent_part"));
    assert!(state.has_descendants("public", "type_showcase"));
    assert!(!state
        .coverage("public", "ctas_table", SchemaCoverageCategory::Columns)
        .unwrap()
        .is_proven());
    assert!(state
        .coverage("public", "child_part", SchemaCoverageCategory::Columns)
        .unwrap()
        .is_proven());
    assert!(state
        .relation("public", "child_inherit")
        .unwrap()
        .columns
        .iter()
        .any(|col| col.name == "c_small"));

    use SchemaCoverageCategory as Cat;
    let altered = state.relation("public", "alter_targets_renamed").unwrap();
    for cat in [
        Cat::Columns,
        Cat::Constraints,
        Cat::Indexes,
        Cat::Partitions,
    ] {
        assert!(altered.coverage.category(cat).is_proven(), "{cat:?}");
    }
    assert_eq!(altered.columns[1].data_type, "bigint");
    assert!(altered.primary_key.is_none());
    assert_eq!(
        altered.inherited_from,
        [("public".into(), "alter_parent".into())]
    );
    assert!(state.relation("public", "alter_targets").is_none());
    let fk_child = state.relation("public", "fk_child").unwrap();
    assert!(fk_child.foreign_keys.is_empty());
    assert!(state.relation("public", "Order").is_some());
}

fn proven(state: &SchemaState, table: &str, cat: SchemaCoverageCategory) -> bool {
    state.coverage("public", table, cat).unwrap().is_proven()
}

#[test]
fn review_regressions_replay_and_coverage() {
    use SchemaCoverageCategory as Cat;
    let dir = fixture_dir("edge-cases");
    let loaded = load_sql_files(&dir, &["03_review_regressions.sql"]);
    let refs: Vec<(&str, &_)> = loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let state = SchemaState::from_named_files(&refs);

    // 1. OWNED BY NONE detaches sequence so DROP TABLE keeps it.
    assert!(state.relation("public", "detached_tbl").is_none());
    let detached = state
        .sequences
        .get(&("public".to_string(), "detached_tbl_id_seq".to_string()))
        .unwrap();
    assert_eq!(detached.owned_by, None);

    // 2. Parsed CREATE POLICY and CREATE TRIGGER mark only target Rls / Triggers unknown.
    assert!(!proven(&state, "policy_target", Cat::Rls));
    assert!(proven(&state, "policy_target", Cat::Triggers));
    assert!(!proven(&state, "trig_target", Cat::Triggers));
    assert!(proven(&state, "trig_target", Cat::Rls));

    // 3. Unsupported EXCLUDE constraint poisons target Constraints and Indexes only.
    assert!(proven(&state, "excl_tbl", Cat::Columns));
    assert!(!proven(&state, "excl_tbl", Cat::Constraints));
    assert!(!proven(&state, "excl_tbl", Cat::Indexes));

    // 4. SET LOCAL expires at COMMIT.
    assert!(state.relation("billing", "inside_tx").is_some());
    assert!(state.relation("public", "after_tx").is_some());
    assert!(state.relation("billing", "after_tx").is_none());

    // 5. Self-referencing inline FK resolves table-level PRIMARY KEY.
    let node = state.relation("public", "node").unwrap();
    let fk = node.foreign_keys.values().next().unwrap();
    assert_eq!(fk.referenced_columns, vec!["id"]);

    // 6. Unnamed CHECK constraints receive distinct names.
    let multi = state.relation("public", "multi_check").unwrap();
    assert_eq!(multi.check_constraints.len(), 4);
    assert!(multi.check_constraints.contains_key("multi_check_a_check"));
    assert!(multi.check_constraints.contains_key("multi_check_b_check"));
    assert!(multi.check_constraints.contains_key("multi_check_check"));
    assert!(multi.check_constraints.contains_key("multi_check_b_check1"));

    let inherited = state.relation("public", "inh_child").unwrap();
    assert_eq!(inherited.columns[0].name, "id");
    assert!(inherited.coverage.columns.is_proven());
    assert!(inherited.coverage.indexes.is_proven());
    assert!(inherited
        .check_constraints
        .contains_key("inh_parent_id_check"));

    // 8. DROP TABLE CASCADE removes transitive inheritance descendants.
    assert!(state.relation("public", "drop_parent").is_none());
    assert!(state.relation("public", "drop_child").is_none());
    assert!(state.relation("public", "drop_grandchild").is_none());

    // 9. Unnamed indexes allocate non-conflicting names.
    let idx_dup = state.relation("public", "idx_dup").unwrap();
    assert_eq!(idx_dup.indexes.len(), 2);
    assert!(idx_dup.indexes.contains_key("idx_dup_id_idx"));
    assert!(idx_dup.indexes.contains_key("idx_dup_id_idx1"));

    // 10. Unqualified DROP TABLE does not remove tables outside search_path.
    assert!(state.relation("private", "secret_tbl").is_some());
}

#[path = "schema_state/auxiliary_replay.rs"]
mod auxiliary_replay;
#[path = "schema_state/coverage_dependencies.rs"]
mod coverage_dependencies;
#[path = "schema_state/coverage_extract.rs"]
mod coverage_extract;
#[path = "schema_state/coverage_paths.rs"]
mod coverage_paths;
#[path = "schema_state/coverage_scope.rs"]
mod coverage_scope;
#[path = "schema_state/review_regressions.rs"]
mod review_regressions;
#[path = "schema_state/table_copies.rs"]
mod table_copies;
#[path = "schema_state/table_copy_matrix.rs"]
mod table_copy_matrix;
