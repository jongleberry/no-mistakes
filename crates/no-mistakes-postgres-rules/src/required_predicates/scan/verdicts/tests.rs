use no_mistakes_postgres_engine::{SqlStatementFileFacts, SqlVerdictStatus};

fn compiled() -> super::super::super::CompiledOptions {
    crate::required_predicates::tests::compile_options(&super::super::super::Options {
        partition_keys: "require".to_string(),
        schema_catalog_path: "schema.json".to_string(),
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn a_partition_key_without_a_catalog_abstains() {
    // Validation requires a path, but a caller can still reach judge without
    // the catalog. Guessing the key would be a wrong Known verdict.
    let judgment = super::judge(
        &super::Obligation::PartitionKey,
        &SqlStatementFileFacts::default(),
        &compiled(),
        None,
    );
    assert_eq!(judgment.status, SqlVerdictStatus::Abstain);
    assert_eq!(
        judgment.reason,
        Some(no_mistakes_postgres_engine::SqlResidualReason::MissingRelationCatalog)
    );
}

#[test]
fn indexed_probes_clear_each_verdict_obligation_but_keep_the_control() {
    use no_mistakes_postgres_engine::statements::extract_sql_statement_facts_with_json_writes;
    use no_mistakes_postgres_engine::SchemaCatalog;
    let catalog = SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-required-predicates/fixture/index-probes/schema.json"
    )))
    .unwrap();
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-required-predicates/fixture/index-probes/constant.sql"
    ));
    let mut facts = extract_sql_statement_facts_with_json_writes(
        sql,
        false,
        None,
        no_mistakes_postgres_engine::statements::SqlLocationDemand::None,
        false,
        true,
        false,
    );
    let control = facts.selects.pop().unwrap();
    let opts = crate::required_predicates::tests::compile_options(
        &serde_yaml::from_str(predicate_input!("probe-options.yml")).unwrap(),
    )
    .unwrap();
    let obligations = super::Obligations::new(&opts);
    let checks = obligations.checks();
    assert_eq!(
        checks,
        [
            "relation:topic_posts:predicate:account_id IS NOT NULL",
            "relation:topic_posts:column:account_id",
            "partition-key"
        ]
    );
    for check in &checks {
        let judgment = obligations.judge(check, &facts, Some(&catalog));
        assert_eq!(judgment.status, SqlVerdictStatus::ProvenClear);
    }
    facts.selects = vec![control];
    for check in &checks {
        let judgment = obligations.judge(check, &facts, Some(&catalog));
        assert_eq!(judgment.status, SqlVerdictStatus::Violation);
    }
    let exempt = crate::required_predicates::tests::compile_options(
        &serde_yaml::from_str(predicate_input!("probe-exemption.yml")).unwrap(),
    )
    .unwrap();
    let exempt_checks = super::Obligations::new(&exempt);
    assert_eq!(exempt_checks.checks(), checks);
    for check in &checks {
        let expected = if check == "partition-key" {
            SqlVerdictStatus::ProvenClear
        } else {
            SqlVerdictStatus::Violation
        };
        assert_eq!(
            exempt_checks.judge(check, &facts, Some(&catalog)).status,
            expected,
            "{check}"
        );
    }
}

#[test]
fn unknown_peer_does_not_hide_unmentioned_missing_partition_or_required_column() {
    use no_mistakes_postgres_engine::statements::extract_sql_statement_facts_with_json_writes;
    use no_mistakes_postgres_engine::SchemaCatalog;
    let catalog = SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-required-predicates/fixture/index-probes/schema.json"
    )))
    .unwrap();
    let sql = predicate_input!("unknown-peer.sql");
    let facts = extract_sql_statement_facts_with_json_writes(
        sql,
        false,
        None,
        no_mistakes_postgres_engine::statements::SqlLocationDemand::None,
        false,
        true,
        false,
    );
    for obligation in [
        super::Obligation::Column("topic_posts", "account_id"),
        super::Obligation::PartitionKey,
    ] {
        let judgment = super::judge(&obligation, &facts, &compiled(), Some(&catalog));
        assert_eq!(judgment.status, SqlVerdictStatus::Violation);
    }
}

#[test]
fn pending_comparisons_reject_self_columns_and_resolve_peers_against_catalog() {
    use no_mistakes_postgres_engine::statements::extract_sql_statement_facts_with_json_writes;
    use no_mistakes_postgres_engine::SchemaCatalog;

    let catalog = SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-required-predicates/fixture/index-probes/schema.json"
    )))
    .unwrap();
    let parse = |sql: &str| {
        extract_sql_statement_facts_with_json_writes(
            sql,
            false,
            None,
            no_mistakes_postgres_engine::statements::SqlLocationDemand::None,
            false,
            true,
            false,
        )
    };
    let check = |sql: &str, table: &str, col: &str| {
        super::judge(
            &super::Obligation::Column(table, col),
            &parse(sql),
            &compiled(),
            Some(&catalog),
        )
    };

    for violation_sql in [
        predicate_input!("self-column.sql"),
        predicate_input!("qualified-id.sql"),
        predicate_input!("bare-id.sql"),
    ] {
        let judgment = check(violation_sql, "topic_posts", "account_id");
        assert_eq!(
            judgment.status,
            SqlVerdictStatus::Violation,
            "{violation_sql}"
        );
    }

    let clear = check(
        predicate_input!("external-tenant.sql"),
        "topic_posts",
        "account_id",
    );
    assert_eq!(clear.status, SqlVerdictStatus::ProvenClear);

    let known_peer_clear = check(
        predicate_input!("catalog-peer.sql"),
        "topic_posts",
        "account_id",
    );
    assert_eq!(known_peer_clear.status, SqlVerdictStatus::ProvenClear);

    for abstain_sql in [
        predicate_input!("unknown-external.sql"),
        predicate_input!("alias-external.sql"),
    ] {
        let judgment = check(abstain_sql, "topic_posts", "account_id");
        assert_eq!(judgment.status, SqlVerdictStatus::Abstain, "{abstain_sql}");
        assert_eq!(
            judgment.reason,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOwner)
        );
    }

    for builtin_sql in [
        predicate_input!("pg-class-unknown.sql"),
        predicate_input!("pg-class-known.sql"),
    ] {
        let judgment = check(builtin_sql, "pg_class", "oid");
        assert_eq!(judgment.status, SqlVerdictStatus::Abstain, "{builtin_sql}");
        assert_eq!(
            judgment.reason,
            Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOwner)
        );
    }
}

#[test]
fn qualified_pending_comparisons_stay_uncertain_without_a_catalog() {
    let sql = predicate_input!("missing-catalog.sql");
    let facts = no_mistakes_postgres_engine::extract_sql_statement_facts(sql);
    let opts = crate::required_predicates::tests::compile_options(&super::super::super::Options {
        relations: vec![super::super::super::RelationOption {
            table: "events".into(),
            require: Vec::new(),
            require_columns: vec!["account_id".into()],
        }],
        ..Default::default()
    })
    .unwrap();
    let judgment = super::judge(
        &super::Obligation::Column("events", "account_id"),
        &facts,
        &opts,
        None,
    );
    assert_eq!(judgment.status, SqlVerdictStatus::Abstain);
}

#[test]
fn column_obligation_keeps_definite_violation_after_uncertain_occurrence() {
    let catalog = no_mistakes_postgres_engine::SchemaCatalog::from_json(predicate_input!(
        "union-events.json"
    ))
    .unwrap();
    let opts = crate::required_predicates::tests::compile_options(&super::super::super::Options {
        relations: vec![super::super::super::RelationOption {
            table: "events".into(),
            require: Vec::new(),
            require_columns: vec!["account_id".into()],
        }],
        ..Default::default()
    })
    .unwrap();

    for sql in [
        predicate_input!("uncertain-union.sql"),
        predicate_input!("qualified-union.sql"),
    ] {
        let facts = no_mistakes_postgres_engine::extract_sql_statement_facts(sql);
        let judgment = super::judge(
            &super::Obligation::Column("events", "account_id"),
            &facts,
            &opts,
            Some(&catalog),
        );
        assert_eq!(judgment.status, SqlVerdictStatus::Violation, "{sql}");
    }
}

#[test]
fn parenthesized_join_alias_rhs_defers_for_catalog_resolution() {
    let catalog = no_mistakes_postgres_engine::SchemaCatalog::from_json(predicate_input!(
        "join-aliases.json"
    ))
    .unwrap();
    let opts = crate::required_predicates::tests::compile_options(&super::super::super::Options {
        relations: vec![super::super::super::RelationOption {
            table: "events".into(),
            require: Vec::new(),
            require_columns: vec!["tenant_id".into()],
        }],
        ..Default::default()
    })
    .unwrap();
    let judge = |sql: &str| {
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(sql),
            &opts,
            Some(&catalog),
        )
    };
    let clear = judge(predicate_input!("alias-billing.sql"));
    assert_eq!(clear.status, SqlVerdictStatus::ProvenClear);

    let self_ref = judge(predicate_input!("alias-other.sql"));
    assert_eq!(self_ref.status, SqlVerdictStatus::Violation);

    let aliased_extra_on = judge(predicate_input!("nested-join.sql"));
    assert_eq!(aliased_extra_on.status, SqlVerdictStatus::ProvenClear);

    let scoped_join_peer = judge(predicate_input!("qualified-join.sql"));
    assert_eq!(scoped_join_peer.status, SqlVerdictStatus::ProvenClear);

    let nested_right_preserved = judge(predicate_input!("right-join.sql"));
    assert_eq!(nested_right_preserved.status, SqlVerdictStatus::Violation);

    let nested_full_preserved = judge(predicate_input!("full-join.sql"));
    assert_eq!(nested_full_preserved.status, SqlVerdictStatus::Violation);

    let nested_left_filtered = judge(predicate_input!("left-join.sql"));
    assert_eq!(nested_left_filtered.status, SqlVerdictStatus::ProvenClear);

    let using_merged_catalog = no_mistakes_postgres_engine::SchemaCatalog::from_json(
        predicate_input!("using-merged.json"),
    )
    .unwrap();
    let judge_merged = |sql: &str| {
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(sql),
            &opts,
            Some(&using_merged_catalog),
        )
    };
    assert_eq!(
        judge_merged(predicate_input!("using-tenant.sql")).status,
        SqlVerdictStatus::ProvenClear
    );
    assert_eq!(
        judge_merged(predicate_input!("on-true.sql")).status,
        SqlVerdictStatus::Violation
    );

    let partial_alias = judge(predicate_input!("renamed-tenant.sql"));
    assert_eq!(partial_alias.status, SqlVerdictStatus::ProvenClear);

    let id_opts =
        crate::required_predicates::tests::compile_options(&super::super::super::Options {
            relations: vec![super::super::super::RelationOption {
                table: "events".into(),
                require: Vec::new(),
                require_columns: vec!["id".into()],
            }],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_input!(
                "renamed-id.sql"
            ),),
            &id_opts,
            Some(&catalog),
        )
        .status,
        SqlVerdictStatus::Violation
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_input!(
                "renamed-tenant.sql"
            ),),
            &opts,
            None,
        )
        .status,
        SqlVerdictStatus::Abstain
    );
}

#[test]
fn round9_inner_join_scope_full_using_and_nested_column_aliases() {
    let catalog = no_mistakes_postgres_engine::SchemaCatalog::from_json(predicate_input!(
        "inner-scopes.json"
    ))
    .unwrap();
    let one_col_accounts = no_mistakes_postgres_engine::SchemaCatalog::from_json(predicate_input!(
        "merged-scopes.json"
    ))
    .unwrap();
    let make_opts = |col: &str| {
        crate::required_predicates::tests::compile_options(&super::super::super::Options {
            relations: vec![super::super::super::RelationOption {
                table: "events".into(),
                require: Vec::new(),
                require_columns: vec![col.into()],
            }],
            ..Default::default()
        })
        .unwrap()
    };
    let tenant_opts = make_opts("tenant_id");
    let id_opts = make_opts("id");

    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_input!(
                "inner-id.sql"
            ),),
            &tenant_opts,
            Some(&one_col_accounts),
        )
        .status,
        SqlVerdictStatus::Violation
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_input!(
                "inner-tenant.sql"
            ),),
            &tenant_opts,
            Some(&one_col_accounts),
        )
        .status,
        SqlVerdictStatus::ProvenClear
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_input!(
                "merged-key.sql"
            ),),
            &id_opts,
            Some(&catalog),
        )
        .status,
        SqlVerdictStatus::Abstain
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "id"),
            &no_mistakes_postgres_engine::extract_sql_statement_facts(predicate_input!(
                "nested-alias.sql"
            ),),
            &id_opts,
            Some(&catalog),
        )
        .status,
        SqlVerdictStatus::Abstain
    );
}

#[test]
fn lateral_output_copy_stays_uncertain_with_catalog_and_parameter_control_clears() {
    use no_mistakes_postgres_engine::statements::extract_sql_statement_facts_with_json_writes;
    use no_mistakes_postgres_engine::SchemaCatalog;

    let catalog = SchemaCatalog::from_json(predicate_input!("lateral.json")).unwrap();
    let parse = |sql: &str| {
        extract_sql_statement_facts_with_json_writes(
            sql,
            false,
            None,
            no_mistakes_postgres_engine::statements::SqlLocationDemand::None,
            false,
            true,
            false,
        )
    };
    let check = |sql: &str| {
        super::judge(
            &super::Obligation::Column("events", "account_id"),
            &parse(sql),
            &compiled(),
            Some(&catalog),
        )
    };

    let lateral = check(predicate_input!("lateral-copy.sql"));
    assert_eq!(lateral.status, SqlVerdictStatus::Abstain);
    assert_eq!(
        lateral.reason,
        Some(no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOwner)
    );

    let control = check(predicate_input!("lateral-parameter.sql"));
    assert_eq!(control.status, SqlVerdictStatus::ProvenClear);
}
