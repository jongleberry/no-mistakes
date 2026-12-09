use crate::codebase::postgres::{SqlStatementFileFacts, SqlVerdictStatus};

fn compiled() -> super::super::super::CompiledOptions {
    super::super::super::compile_options(&super::super::super::Options {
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
    assert_eq!(judgment.reason, Some("missing-relation-catalog"));
}

#[test]
fn indexed_probes_clear_each_verdict_obligation_but_keep_the_control() {
    use crate::codebase::postgres::statements::extract_sql_statement_facts_with_json_writes;
    use crate::codebase::postgres::SchemaCatalog;
    let root =
        crate::test_support::rule_fixture_root("postgres-required-predicates").join("index-probes");
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-required-predicates/fixture/index-probes/constant.sql"
    ));
    let mut facts = extract_sql_statement_facts_with_json_writes(
        sql,
        false,
        None,
        crate::codebase::postgres::statements::SqlLocationDemand::None,
        false,
        true,
        false,
    );
    let control = facts.selects.pop().unwrap();
    for obligation in [
        super::Obligation::Text("topic_posts", "account_id IS NOT NULL"),
        super::Obligation::Column("topic_posts", "account_id"),
        super::Obligation::PartitionKey,
    ] {
        let judgment = super::judge(&obligation, &facts, &compiled(), Some(&catalog));
        assert_eq!(judgment.status, SqlVerdictStatus::ProvenClear);
    }
    facts.selects = vec![control];
    for obligation in [
        super::Obligation::Text("topic_posts", "account_id IS NOT NULL"),
        super::Obligation::Column("topic_posts", "account_id"),
        super::Obligation::PartitionKey,
    ] {
        let judgment = super::judge(&obligation, &facts, &compiled(), Some(&catalog));
        assert_eq!(judgment.status, SqlVerdictStatus::Violation);
    }
}

#[test]
fn unknown_peer_does_not_hide_unmentioned_missing_partition_or_required_column() {
    use crate::codebase::postgres::statements::extract_sql_statement_facts_with_json_writes;
    use crate::codebase::postgres::SchemaCatalog;
    let root =
        crate::test_support::rule_fixture_root("postgres-required-predicates").join("index-probes");
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let sql = "SELECT topic_posts.id FROM topic_posts JOIN unknown_peer ON topic_posts.id = unknown_peer.id";
    let facts = extract_sql_statement_facts_with_json_writes(
        sql,
        false,
        None,
        crate::codebase::postgres::statements::SqlLocationDemand::None,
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
    use crate::codebase::postgres::statements::extract_sql_statement_facts_with_json_writes;
    use crate::codebase::postgres::SchemaCatalog;

    let root =
        crate::test_support::rule_fixture_root("postgres-required-predicates").join("index-probes");
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let parse = |sql: &str| {
        extract_sql_statement_facts_with_json_writes(
            sql,
            false,
            None,
            crate::codebase::postgres::statements::SqlLocationDemand::None,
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
        "SELECT topic_posts.id FROM topic_posts JOIN unknown_peer ON topic_posts.id = unknown_peer.id WHERE topic_posts.account_id = account_id",
        "SELECT topic_posts.id FROM topic_posts JOIN unknown_peer ON topic_posts.id = unknown_peer.id WHERE topic_posts.account_id = id",
        "SELECT topic_posts.id FROM topic_posts JOIN unknown_peer ON topic_posts.id = unknown_peer.id WHERE account_id = id",
    ] {
        let judgment = check(violation_sql, "topic_posts", "account_id");
        assert_eq!(judgment.status, SqlVerdictStatus::Violation, "{violation_sql}");
    }

    let clear = check(
        "SELECT topic_posts.id FROM topic_posts JOIN unknown_peer ON topic_posts.id = unknown_peer.id WHERE topic_posts.account_id = external_tenant_id",
        "topic_posts",
        "account_id",
    );
    assert_eq!(clear.status, SqlVerdictStatus::ProvenClear);

    let known_peer_clear = check(
        "SELECT topic_posts.id FROM topic_posts JOIN pg_class ON topic_posts.id = pg_class.oid WHERE account_id = relname",
        "topic_posts",
        "account_id",
    );
    assert_eq!(known_peer_clear.status, SqlVerdictStatus::ProvenClear);

    for abstain_sql in [
        "SELECT topic_posts.id FROM topic_posts JOIN unknown_peer ON topic_posts.id = unknown_peer.id WHERE account_id = external_tenant_id",
        "SELECT t.a FROM topic_posts t(a, b, c, d) JOIN unknown_peer ON t.a = unknown_peer.id WHERE t.c = external_tenant_id",
    ] {
        let judgment = check(abstain_sql, "topic_posts", "account_id");
        assert_eq!(judgment.status, SqlVerdictStatus::Abstain, "{abstain_sql}");
        assert_eq!(judgment.reason, Some("unknown-relation-owner"));
    }

    for builtin_sql in [
        "SELECT p.oid FROM pg_class p JOIN unknown_peer u ON p.relname = u.id WHERE p.oid = relallfrozen",
        "SELECT p.oid FROM pg_class p JOIN topic_posts tp ON p.relname = tp.id WHERE oid = relallfrozen",
    ] {
        let judgment = check(builtin_sql, "pg_class", "oid");
        assert_eq!(judgment.status, SqlVerdictStatus::Abstain, "{builtin_sql}");
        assert_eq!(judgment.reason, Some("unknown-relation-owner"));
    }
}

#[test]
fn qualified_pending_comparisons_stay_uncertain_without_a_catalog() {
    let sql = "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE e.account_id = tenant_id";
    let facts = crate::codebase::postgres::extract_sql_statement_facts(sql);
    let opts = super::super::super::compile_options(&super::super::super::Options {
        relations: vec![super::super::super::RelationOption {
            table: "events".into(),
            require: Vec::new(),
            require_columns: vec!["account_id".into()],
        }],
        ..Default::default()
    })
    .unwrap();
    let judgment = super::judge(&super::Obligation::Column("events", "account_id"), &facts, &opts, None);
    assert_eq!(judgment.status, SqlVerdictStatus::Abstain);
}

#[test]
fn column_obligation_keeps_definite_violation_after_uncertain_occurrence() {
    let catalog = crate::codebase::postgres::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"events":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1},"account_id":{"dataType":"bigint","ordinalPosition":2}}}}}"#,
    )
    .unwrap();
    let opts = super::super::super::compile_options(&super::super::super::Options {
        relations: vec![super::super::super::RelationOption {
            table: "events".into(),
            require: Vec::new(),
            require_columns: vec!["account_id".into()],
        }],
        ..Default::default()
    })
    .unwrap();

    for sql in [
        "SELECT id FROM events JOIN unknown_peer ON events.id = unknown_peer.id WHERE account_id = external_id UNION ALL SELECT id FROM events",
        "SELECT id FROM audit.events UNION ALL SELECT id FROM events",
    ] {
        let facts = crate::codebase::postgres::extract_sql_statement_facts(sql);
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
    let catalog = crate::codebase::postgres::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"events":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1},"account_id":{"dataType":"bigint","ordinalPosition":2},"tenant_id":{"dataType":"bigint","ordinalPosition":3},"other_col":{"dataType":"bigint","ordinalPosition":4}}},"accounts":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1},"billing_tenant_id":{"dataType":"bigint","ordinalPosition":2}}},"other":{"columns":{"other_id":{"dataType":"bigint","ordinalPosition":1}}},"teams":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1},"tenant_id":{"dataType":"bigint","ordinalPosition":2}}}}}"#,
    )
    .unwrap();
    let opts = super::super::super::compile_options(&super::super::super::Options {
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
            &crate::codebase::postgres::extract_sql_statement_facts(sql),
            &opts,
            Some(&catalog),
        )
    };
    let clear = judge(
        "SELECT * FROM (events e JOIN accounts a ON a.id = e.account_id) AS j WHERE tenant_id = j.billing_tenant_id",
    );
    assert_eq!(clear.status, SqlVerdictStatus::ProvenClear);

    let self_ref = judge(
        "SELECT * FROM (events e JOIN accounts a ON a.id = e.account_id) AS j WHERE tenant_id = j.other_col",
    );
    assert_eq!(self_ref.status, SqlVerdictStatus::Violation);

    let aliased_extra_on = judge(
        "SELECT * FROM (other o JOIN (events e CROSS JOIN accounts a) AS e ON e.tenant_id = $1) AS k(renamed)",
    );
    assert_eq!(aliased_extra_on.status, SqlVerdictStatus::ProvenClear);

    let scoped_join_peer = judge(
        "SELECT * FROM (events e JOIN accounts a ON a.id = e.id) AS j JOIN teams t ON TRUE WHERE j.tenant_id = $1",
    );
    assert_eq!(scoped_join_peer.status, SqlVerdictStatus::ProvenClear);

    let nested_right_preserved = judge(
        "SELECT * FROM (other o RIGHT JOIN (events e CROSS JOIN accounts a) AS j ON j.tenant_id = $1) AS k(renamed)",
    );
    assert_eq!(nested_right_preserved.status, SqlVerdictStatus::Violation);

    let nested_full_preserved = judge(
        "SELECT * FROM (other o FULL JOIN (events e CROSS JOIN accounts a) AS j ON j.tenant_id = $1) AS k(renamed)",
    );
    assert_eq!(nested_full_preserved.status, SqlVerdictStatus::Violation);

    let nested_left_filtered = judge(
        "SELECT * FROM (other o LEFT JOIN (events e CROSS JOIN accounts a) AS j ON j.tenant_id = $1) AS k(renamed)",
    );
    assert_eq!(nested_left_filtered.status, SqlVerdictStatus::ProvenClear);

    let using_merged_catalog = crate::codebase::postgres::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"events":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1},"tenant_id":{"dataType":"bigint","ordinalPosition":2}}},"accounts":{"columns":{"account_id":{"dataType":"bigint","ordinalPosition":1},"tenant_id":{"dataType":"bigint","ordinalPosition":2}}}}}"#,
    )
    .unwrap();
    let judge_merged = |sql: &str| {
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &crate::codebase::postgres::extract_sql_statement_facts(sql),
            &opts,
            Some(&using_merged_catalog),
        )
    };
    assert_eq!(
        judge_merged("SELECT * FROM (events e JOIN accounts a USING (tenant_id)) AS e WHERE e.tenant_id = $1").status,
        SqlVerdictStatus::ProvenClear
    );
    assert_eq!(
        judge_merged("SELECT * FROM (events e JOIN accounts a ON TRUE) AS e WHERE e.tenant_id = $1").status,
        SqlVerdictStatus::Violation
    );

    let partial_alias = judge(
        "SELECT * FROM (events e CROSS JOIN accounts a) AS e(renamed) WHERE e.tenant_id = $1",
    );
    assert_eq!(partial_alias.status, SqlVerdictStatus::ProvenClear);

    let id_opts = super::super::super::compile_options(&super::super::super::Options {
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
            &crate::codebase::postgres::extract_sql_statement_facts(
                "SELECT * FROM (events e CROSS JOIN accounts a) AS e(renamed) WHERE e.id = $1",
            ),
            &id_opts,
            Some(&catalog),
        )
        .status,
        SqlVerdictStatus::Violation
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &crate::codebase::postgres::extract_sql_statement_facts(
                "SELECT * FROM (events e CROSS JOIN accounts a) AS e(renamed) WHERE e.tenant_id = $1",
            ),
            &opts,
            None,
        )
        .status,
        SqlVerdictStatus::Abstain
    );
}

#[test]
fn round9_inner_join_scope_full_using_and_nested_column_aliases() {
    let catalog = crate::codebase::postgres::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"events":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1},"tenant_id":{"dataType":"bigint","ordinalPosition":2}}},"accounts":{"columns":{"account_id":{"dataType":"bigint","ordinalPosition":1},"tenant_id":{"dataType":"bigint","ordinalPosition":2}}},"teams":{"columns":{"team_id":{"dataType":"bigint","ordinalPosition":1}}}}}"#,
    )
    .unwrap();
    let one_col_accounts = crate::codebase::postgres::SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"events":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1},"tenant_id":{"dataType":"bigint","ordinalPosition":2}}},"accounts":{"columns":{"id":{"dataType":"bigint","ordinalPosition":1}}}}}"#,
    )
    .unwrap();
    let make_opts = |col: &str| {
        super::super::super::compile_options(&super::super::super::Options {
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
            &crate::codebase::postgres::extract_sql_statement_facts(
                "SELECT * FROM (accounts a JOIN events e ON e.id = $1) AS j(account_id, event_id, id)",
            ),
            &tenant_opts,
            Some(&one_col_accounts),
        )
        .status,
        SqlVerdictStatus::Violation
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "tenant_id"),
            &crate::codebase::postgres::extract_sql_statement_facts(
                "SELECT * FROM (accounts a JOIN events e ON e.tenant_id = $1) AS j(account_id, event_id, tid)",
            ),
            &tenant_opts,
            Some(&one_col_accounts),
        )
        .status,
        SqlVerdictStatus::ProvenClear
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "id"),
            &crate::codebase::postgres::extract_sql_statement_facts(
                "SELECT * FROM (events FULL JOIN accounts USING (tenant_id)) AS j(k) WHERE j.k = $1",
            ),
            &id_opts,
            Some(&catalog),
        )
        .status,
        SqlVerdictStatus::Abstain
    );
    assert_eq!(
        super::judge(
            &super::Obligation::Column("events", "id"),
            &crate::codebase::postgres::extract_sql_statement_facts(
                "SELECT * FROM ((events CROSS JOIN accounts) AS i(event_id, id) CROSS JOIN teams) AS j WHERE j.id = $1",
            ),
            &id_opts,
            Some(&catalog),
        )
        .status,
        SqlVerdictStatus::Abstain
    );
}

#[test]
fn lateral_output_copy_stays_uncertain_with_catalog_and_parameter_control_clears() {
    use crate::codebase::postgres::statements::extract_sql_statement_facts_with_json_writes;
    use crate::codebase::postgres::SchemaCatalog;

    let catalog = SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{"events":{"columns":{"account_id":{"dataType":"bigint","ordinalPosition":1}}}}}"#,
    )
    .unwrap();
    let parse = |sql: &str| {
        extract_sql_statement_facts_with_json_writes(
            sql,
            false,
            None,
            crate::codebase::postgres::statements::SqlLocationDemand::None,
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

    let lateral = check(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT e.aid AS copied_id) AS d WHERE aid = d.copied_id",
    );
    assert_eq!(lateral.status, SqlVerdictStatus::Abstain);
    assert_eq!(lateral.reason, Some("unknown-relation-owner"));

    let control = check(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT e.aid AS copied_id) AS d WHERE aid = $1",
    );
    assert_eq!(control.status, SqlVerdictStatus::ProvenClear);
}
