use super::*;

#[test]
fn review_regressions_restrict_copy_and_conditional_set_config() {
    let dir = fixture_dir("edge-cases");
    let copy_loaded = load_sql_files(&dir, &["04_restrict_copy.sql"]);
    assert!(
        copy_loaded[0]
            .1
            .ddl_facts()
            .unanalyzable_statements
            .is_empty(),
        "{:#?}",
        copy_loaded[0].1.ddl_facts().unanalyzable_statements
    );
    let refs: Vec<(&str, &_)> = copy_loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let copy_state = SchemaState::from_named_files(&refs);
    assert!(copy_state.relation("public", "after_copy").is_some());

    let cond_loaded = load_sql_files(&dir, &["05_conditional_set_config.sql"]);
    let refs: Vec<(&str, &_)> = cond_loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let cond_state = SchemaState::from_named_files(&refs);
    assert!(cond_state.relation("public", "after_cond_cfg").is_some());
    assert!(cond_state
        .relation("wrong_schema", "after_cond_cfg")
        .is_none());
    assert!(proven(
        &cond_state,
        "before_cond_cfg",
        SchemaCoverageCategory::Columns
    ));

    use SchemaCoverageCategory as Cat;
    let r2 = load_sql_files(&dir, &["06_review_round2.sql"]);
    let refs: Vec<(&str, &_)> = r2.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let s = SchemaState::from_named_files(&refs);
    let has_seq = |name: &str| {
        s.sequences
            .contains_key(&("public".to_string(), name.to_string()))
    };
    let defer = s.relation("public", "defer_tbl").unwrap();
    assert!(!defer.indexes["defer_tbl_code_key"].immediate);
    assert!(defer.indexes["defer_tbl_pkey"].immediate);
    let owner = s.relation("public", "idx_owner").unwrap();
    assert!(owner.coverage.indexes.is_proven());
    assert!(!owner.indexes.contains_key("idx_owner_rename"));
    assert!(owner.indexes.contains_key("idx_owner_renamed"));
    assert_eq!(
        s.coverage("public", "idx_sibling", Cat::Indexes),
        Some(&CategoryCoverage::Proven)
    );
    assert!(!proven(&s, "alter_excl", Cat::Indexes));
    assert!(s.relation("App", "case_tbl").is_some());
    assert!(s.relation("app", "case_tbl").is_none());
    for tbl in ["like_dst", "part_child"] {
        for cat in [Cat::Columns, Cat::Constraints, Cat::Indexes] {
            assert!(proven(&s, tbl, cat), "{tbl}.{cat:?}");
        }
    }
    assert!(s.relation("public", "seq_collision").is_none());
    assert!(has_seq("ser_tbl_id_seq") && has_seq("ser_tbl_id_seq1"));
    assert!(s.relation("public", "idx_b").unwrap().indexes.is_empty());
    assert!(!has_seq("tbl_seq_clash"));
}

#[test]
fn replays_statement_dependencies_and_namespace_changes() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["09_replay_dependencies.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let node = state.relation("public", "replay_node").unwrap();
    assert_eq!(node.foreign_keys.len(), 1);
    assert_eq!(
        node.foreign_keys["replay_node_parent_id_fkey"].referenced_columns,
        ["id"]
    );
    assert!(node.coverage.all_proven());
    let included = state.relation("public", "include_keys").unwrap();
    assert_eq!(included.indexes.len(), 2);
    assert!(included
        .indexes
        .contains_key("include_keys_code_payload_key"));
    for index in included.indexes.values() {
        assert_eq!(index.include_columns, ["payload"]);
        assert!(index.definition.ends_with(" INCLUDE (payload)"));
    }
    let released = state.relation("public", "released").unwrap();
    assert_eq!(released.primary_key.as_ref().unwrap().name, "released_pkey");
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "missing".into())));
    let attached = state.relation("public", "attach_child").unwrap();
    assert!(attached.coverage.indexes.is_proven());
    assert_eq!(
        attached.partition_of,
        Some(("public".into(), "attach_parent".into()))
    );
    assert!(state.relation("audit", "dollar_path").is_some());
    let shadowed = state.relation("public", "shadow_seq").unwrap();
    assert_eq!(
        shadowed.columns[0].default_expression.as_deref(),
        Some("nextval('public.shadow_seq_id_seq'::regclass)")
    );
    assert!(state
        .sequences
        .contains_key(&("public".into(), "shadow_seq_id_seq".into())));
}

#[test]
fn drop_index_respects_implicit_and_explicit_temporary_schema_order() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["temp_index_path.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let indexes = &state
        .relation("public", "persistent_index_owner")
        .unwrap()
        .indexes;
    assert!(indexes.contains_key("implicit_idx"));
    assert!(!indexes.contains_key("explicit_idx"));
}

#[test]
fn conditional_and_cascading_constraint_drops_preserve_the_right_evidence() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["conditional_constraint.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    use SchemaCoverageCategory as Cat;
    assert!(!proven(&state, "conditional_key", Cat::Constraints));
    assert!(!proven(&state, "conditional_key", Cat::Indexes));
    assert!(proven(&state, "stable_key", Cat::Constraints));
    assert!(proven(&state, "stable_key", Cat::Indexes));
    assert!(!proven(&state, "stable_key", Cat::Columns));
    assert!(!proven(&state, "may_disappear", Cat::Columns));
    for table in ["referencing_key", "referencing_column"] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.constraints.is_proven());
        assert!(relation.foreign_keys.is_empty());
    }
}

#[test]
fn search_path_literals_and_cascading_type_drop_have_replay_evidence() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["schema_type_and_path.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let escaped = state.relation("escaped_path", "escaped_set").unwrap();
    assert_eq!(escaped.columns[0].data_type, "integer");
    assert!(!escaped.columns[0].nullable);
    assert_eq!(escaped.columns[2].data_type, "character(1)");
    assert_eq!(escaped.columns[3].data_type, "character varying(12)");
    assert_eq!(escaped.columns[4].data_type, "bit varying(12)");
    assert_eq!(escaped.columns[5].data_type, "bit(1)");
    assert!(state
        .sequences
        .contains_key(&("escaped_path".into(), "escaped_set_id_seq".into())));
    assert!(state.relation("123", "numeric_schema").is_some());
    assert!(state.relation("a\"b", "quoted_schema").is_some());
    let owner = state.relation("public", "type_owner").unwrap();
    assert!(owner.coverage.columns.is_proven());
    assert!(owner.columns.is_empty());
}

#[test]
fn unresolved_session_path_survives_commit_but_unresolved_local_path_does_not() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["unknown_path_scope.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    assert!(state.relation("public", "unknown_after_commit").is_none());
    assert!(state
        .relation("application", "unknown_after_commit")
        .is_none());
    assert!(state.relation("public", "public_after_local").is_some());
}

#[test]
fn cascading_sequence_removals_and_partition_triggers_follow_dependencies() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["cascading_dependencies.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    use SchemaCoverageCategory as Cat;
    assert!(!proven(&state, "uses_sequence", Cat::Columns));
    for name in ["trigger_middle", "trigger_leaf"] {
        let partition = state.relation("public", name).unwrap();
        assert!(partition.coverage.triggers.is_proven());
        assert!(partition.triggers.contains_key("after_insert"));
    }
    let inherited = state.relation("public", "trigger_inheritance").unwrap();
    assert!(inherited.coverage.triggers.is_proven());
    assert!(inherited.triggers.is_empty());
}

#[test]
fn serial_names_fit_postgres_limit_and_rebalance_on_collision() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["generated_name_limits.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let serial_table = "a".repeat(40);
    let rel = state.relation("public", &serial_table).unwrap();
    assert!(rel
        .foreign_keys
        .contains_key(&format!("{}_{}_fkey", "a".repeat(29), "b".repeat(28))));
    assert!(rel.check_constraints.contains_key(&format!(
        "{}_{}_check",
        "a".repeat(28),
        "b".repeat(28)
    )));
    let sequence_name = format!("{}_{}_seq1", "a".repeat(29), "b".repeat(28));
    assert_eq!(sequence_name.len(), 63);
    assert!(state
        .sequences
        .contains_key(&("public".into(), sequence_name.clone())));
    assert_eq!(
        state.relation("public", &serial_table).unwrap().columns[0].default_expression,
        Some(format!("nextval('{sequence_name}'::regclass)")),
    );
}

#[test]
fn normalizes_index_and_constraint_keys_without_folding_quoted_identifiers() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["index_column_case.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let relation = state.relation("public", "index_case").unwrap();
    assert!(!relation.columns[0].nullable);
    assert!(relation.columns[1].nullable);
    assert_eq!(relation.primary_key.as_ref().unwrap().columns, ["id"]);
    assert_eq!(
        relation.unique_constraints.values().next().unwrap().columns,
        ["ID"]
    );
    let keys = &relation.indexes["index_case_both_idx"].keys;
    assert_eq!(keys[0].column.as_deref(), Some("id"));
    assert_eq!(keys[1].column.as_deref(), Some("ID"));
}

#[test]
fn schema_uncertainty_follows_affected_categories_and_path_scope() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["late_schema_uncertainty.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    use SchemaCoverageCategory as Cat;
    assert!(state.relation("path_case", "cast_projection").is_some());
    assert!(state.relation("public", "reset_projection").is_some());
    assert!(!proven(&state, "rename_type_owner", Cat::Columns));
    for table in ["existing_reference", "implicit_reference"] {
        let relation = state.relation("public", table).unwrap();
        assert!(relation.coverage.constraints.is_proven());
        let fk = relation.foreign_keys.values().next().unwrap();
        assert_eq!(fk.referenced_columns, ["new_id"]);
    }
    assert!(!proven(&state, "only_index_uncertain", Cat::Indexes));
    assert!(proven(&state, "only_index_uncertain", Cat::Constraints));
    assert!(proven(&state, "only_index_uncertain", Cat::Columns));
}

#[test]
fn cascading_drop_of_potentially_untracked_sequence_invalidates_defaults() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["opaque_sequence_drop.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    use SchemaCoverageCategory as Cat;
    assert!(!proven(&state, "uses_untracked_sequence", Cat::Columns));
    assert!(proven(&state, "uses_untracked_sequence", Cat::Constraints));
}

#[test]
fn derived_objects_keep_only_proven_catalog_facts() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["derived_objects.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    use SchemaCoverageCategory as Cat;
    let referencing = state.relation("public", "referencing").unwrap();
    assert!(referencing.coverage.constraints.is_proven());
    assert_eq!(
        referencing
            .foreign_keys
            .values()
            .next()
            .unwrap()
            .referenced_table,
        "renamed"
    );
    let inherited = state.relation("public", "inherited").unwrap();
    assert!(inherited.coverage.columns.is_proven());
    assert_eq!(inherited.columns[1].name, "payload");
    assert!(!proven(&state, "partitioned", Cat::Indexes));
    assert!(proven(&state, "partitioned", Cat::Columns));
    assert!(!proven(&state, "unknown_partition", Cat::Triggers));
    let formats = state.relation("public", "formats").unwrap();
    assert_eq!(formats.columns[0].data_type, "bpchar");
    assert_eq!(formats.columns[1].data_type, "character(2)");
    assert!(formats.check_constraints.contains_key("formats_check"));
    assert!(formats.check_constraints.contains_key("formats_a_check"));
}

#[test]
fn cascade_invalidates_expression_categories_on_candidate_relations() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["drop_expression_dependencies.sql"],
    );
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    use SchemaCoverageCategory as Cat;
    assert!(!proven(&state, "defaults", Cat::Columns));
    assert!(!proven(&state, "checks", Cat::Constraints));
    assert!(state
        .relation("public", "unaffected")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn conditional_policy_marks_only_the_target_row_security_unknown() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["conditional_policy.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let target = state.relation("public", "restricted_rows").unwrap();
    assert!(matches!(
        &target.coverage.rls,
        CategoryCoverage::Unknown { file, line: 7, .. } if file == "conditional_policy.sql"
    ));
    assert!(target.coverage.triggers.is_proven());
    assert!(target.coverage.columns.is_proven());
    assert!(state
        .relation("public", "unrelated_rows")
        .unwrap()
        .coverage
        .all_proven());
}
