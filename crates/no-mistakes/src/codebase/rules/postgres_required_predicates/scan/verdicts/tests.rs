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
