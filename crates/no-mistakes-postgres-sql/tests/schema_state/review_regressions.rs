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
fn round4_review_regressions_do_temp_partitions_views_and_unmodeled_ddl() {
    use SchemaCoverageCategory as Cat;
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["09_review_round4.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    assert!(!proven(&state, "do_ret", Cat::Columns));
    assert!(!proven(&state, "nn_tbl", Cat::Columns));
    let public_rep = state.relation("public", "t_rep").unwrap();
    assert!(public_rep.columns.iter().all(|c| c.name != "temp_only"));
    let public_part0 = state.relation("public", "t_part0").unwrap();
    assert!(public_part0
        .columns
        .iter()
        .any(|c| c.name == "after_commit"));
    let g_mid = state.relation("public", "g_mid").unwrap();
    let g_leaf = state.relation("public", "g_leaf").unwrap();
    assert!(g_mid.partition_of.is_none());
    assert_eq!(
        g_leaf.partition_of.as_ref(),
        Some(&("public".to_string(), "g_mid".to_string()))
    );
    assert!(proven(&state, "g_mid", Cat::Columns));
    assert!(proven(&state, "g_leaf", Cat::Columns));
    let v_idx_t = state.relation("public", "v_idx_t").unwrap();
    assert!(v_idx_t.indexes.contains_key("v_idx_t_a_idx1"));
    assert!(state.relation("public", "mv_tbl").is_some());
    assert!(!proven(&state, "ctas_t", Cat::Constraints));
    assert!(!proven(&state, "ctas_t", Cat::Indexes));
    assert!(proven(&state, "trig_unc", Cat::Triggers));
    assert!(state
        .relation("public", "trig_unc")
        .unwrap()
        .triggers
        .is_empty());
    assert!(!proven(&state, "trig_root", Cat::Triggers));
    assert!(state.relation("public", "temp_ok").is_some());
    let child_fk = state.relation("public", "child_fk").unwrap();
    assert_eq!(
        child_fk
            .foreign_keys
            .values()
            .next()
            .unwrap()
            .referenced_schema,
        "s1"
    );

    let alter_type = load_sql_files(&fixture_dir("edge-cases"), &["09_alter_type.sql"]);
    let type_state = SchemaState::from_named_files(&[(alter_type[0].0.as_str(), &alter_type[0].1)]);
    assert!(!proven(&type_state, "type_idx_t", Cat::Columns));
    assert!(!proven(&type_state, "type_idx_t", Cat::Indexes));

    let drop_owned = load_sql_files(&fixture_dir("edge-cases"), &["09_drop_owned.sql"]);
    let owned_state =
        SchemaState::from_named_files(&[(drop_owned[0].0.as_str(), &drop_owned[0].1)]);
    assert!(!proven(&owned_state, "owned_tbl", Cat::Columns));

    let select_into = load_sql_files(&fixture_dir("edge-cases"), &["09_select_into.sql"]);
    let into_state =
        SchemaState::from_named_files(&[(select_into[0].0.as_str(), &select_into[0].1)]);
    assert!(proven(&into_state, "keep_tbl", Cat::Columns));
    assert!(proven(&into_state, "keep_tbl", Cat::Constraints));
    assert!(proven(&into_state, "keep_tbl", Cat::Indexes));
    assert!(into_state.relation("public", "v").is_none());
    assert!(!proven(&into_state, "into_tbl", Cat::Columns));
    assert!(into_state.relation("pg_temp", "temp_into").is_none());
    assert!(into_state.relation("public", "a").is_none());

    let round5 = load_sql_files(&fixture_dir("edge-cases"), &["09_review_round5.sql"]);
    let r5_state = SchemaState::from_named_files(&[(round5[0].0.as_str(), &round5[0].1)]);
    assert!(!proven(&r5_state, "ctas_plain", Cat::Columns));
    assert!(proven(&r5_state, "ctas_plain", Cat::Constraints));
    assert!(proven(&r5_state, "ctas_plain", Cat::Indexes));
    assert!(!proven(&r5_state, "ctas_unique", Cat::Constraints));
    assert!(!proven(&r5_state, "ctas_unique", Cat::Indexes));
    assert!(r5_state.relation("public", "stale_t").is_none());
    assert!(proven(&r5_state, "casc_idx", Cat::Indexes));
    assert!(r5_state
        .relation("public", "casc_idx")
        .unwrap()
        .indexes
        .contains_key("casc_idx_a_idx1"));
    let arm_cols: Vec<_> = r5_state
        .relation("public", "arm_ret")
        .unwrap()
        .columns
        .iter()
        .map(|col| col.name.as_str())
        .collect();
    assert_eq!(arm_cols, ["id"]);
    assert!(round5[0]
        .1
        .ddl_facts()
        .schema_events
        .iter()
        .all(|ev| !format!("{:?}", ev.kind).contains("dead")));

    let round6 = load_sql_files(&fixture_dir("edge-cases"), &["09_review_round6.sql"]);
    let r6 = SchemaState::from_named_files(&[(round6[0].0.as_str(), &round6[0].1)]);
    assert!(proven(&r6, "part_ren", Cat::Partitions));
    assert_eq!(
        r6.relation("public", "part_ren").unwrap().columns[0].name,
        "key_id"
    );
    let nnd_t = r6.relation("public", "nnd_t").unwrap();
    assert_eq!(nnd_t.indexes.len(), 2);
    assert!(nnd_t
        .indexes
        .values()
        .all(|idx| idx.definition.contains("NULLS NOT DISTINCT")));
    let def_t = r6.relation("public", "def_t").unwrap();
    assert!(!def_t.indexes.values().next().unwrap().immediate);
    assert!(def_t.foreign_keys.values().next().unwrap().deferrable);
    assert!(r6
        .sequences
        .contains_key(&("public".to_string(), "def_t_seq_col_seq1".to_string())));
    let vt = r6.relation("public", "vt").unwrap();
    assert_eq!(vt.primary_key.as_ref().unwrap().name, "vt_pkey1");
    assert!(r6
        .sequences
        .contains_key(&("public".to_string(), "vt_id_seq1".to_string())));
    assert!(r6.relation("public", "s").is_none());
    assert!(r6
        .sequences
        .contains_key(&("public".to_string(), "s".to_string())));
    assert!(r6.relation("public", "s_tmp").is_some());
    assert!(r6.relation("pg_temp", "s_tmp").is_none());
    assert!(r6.relation("public", "inh_child").is_none());

    let round7 = load_sql_files(&fixture_dir("edge-cases"), &["09_review_round7.sql"]);
    let r7 = SchemaState::from_named_files(&[(round7[0].0.as_str(), &round7[0].1)]);
    assert!(r7.relation("public", "v1").is_some());
    assert!(r7.relation("public", "v2").is_some());
    assert!(r7.relation("other", "v2").is_some());
    assert!(!proven(&r7, "mood_t", Cat::Constraints));
    assert!(r7.relation("public", "after_local_sc").is_some());
    assert!(proven(&r7, "keep_rout_t", Cat::Columns));
    assert!(!proven(&r7, "rout_t", Cat::Columns));
    assert!(r7.relation("public", "after_nested_sc").is_none());
    assert!(r7
        .relation("public", "survive_v")
        .is_some_and(|rel| rel.kind == no_mistakes_postgres_sql::SchemaRelationKind::View));
    assert!(r7.relation("public", "ambig_v").is_none());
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
