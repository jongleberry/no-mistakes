// Output cases moved to cli_postgres_snapshot_required_predicates.
use super::super::*;
use super::{config_yaml, fixture, messages};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::postgres::SchemaCatalog;
use std::sync::Arc;

#[test]
fn prepared_catalog_is_used_instead_of_loading_a_missing_file() {
    let root = fixture("columns");
    let sql = no_mistakes_invocation::RepoPath::resolve_os_path(&root, "sql/fail-kind.sql");
    let schema = no_mistakes_invocation::RepoPath::resolve_os_path(&root, "schema.json");
    let sources = super::super::super::source_store_for_files(&[schema.clone(), sql.clone()]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let mut facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(&root, std::slice::from_ref(&sql), Arc::clone(&sources), &config_yaml("sqlInclude: [sql/**/*.sql]\nrelations: [{table: events, requireColumns: [account_id]}]\n"), &[RULE_ID]).unwrap();
    facts
        .postgres_catalogs_mut()
        .insert("missing/schema.json".to_string(), Ok(Arc::new(catalog)));
    let findings = check_with_files_sources_and_facts(
        &root,
        &config_yaml(
            "sqlInclude: [\"sql/**/*.sql\"]\nschemaCatalogPath: missing/schema.json\npartitionKeys: require\n",
        ),
        std::slice::from_ref(&sql),
        &sources,
        &facts,
    )
    .unwrap();
    assert!(
        messages(&findings).contains("partition key column account_id"),
        "{findings:?}"
    );
    let missing = check_with_files_sources_and_facts(
        &root,
        &config_yaml(
            "sqlInclude: [\"sql/**/*.sql\"]\nschemaCatalogPath: missing/schema.json\npartitionKeys: require\n",
        ),
        std::slice::from_ref(&sql),
        &sources,
        &CheckFactMap::default(),
    );
    assert!(
        missing.is_err(),
        "load path must fail when the catalog file is absent"
    );
    let mut failed = facts;
    failed.postgres_catalogs_mut().insert(
        "missing/schema.json".to_string(),
        Err(Arc::new(anyhow::anyhow!("catalog failed"))),
    );
    let recorded = check_with_files_sources_and_facts(
        &root,
        &config_yaml(
            "sqlInclude: [\"sql/**/*.sql\"]\nschemaCatalogPath: missing/schema.json\npartitionKeys: require\n",
        ),
        std::slice::from_ref(&sql),
        &sources,
        &failed,
    );
    assert!(recorded.unwrap_err().to_string().contains("catalog failed"));
}

#[test]
fn unresolved_alias_with_predicate_uses_uncertainty_policy_without_catalog() {
    let root = fixture("unresolved-alias-no-catalog");
    let sql = no_mistakes_invocation::RepoPath::resolve_os_path(&root, "sql/query.sql");
    let sources = super::super::super::source_store_for_files(std::slice::from_ref(&sql));

    let ignored = check_with_files_and_sources(
        &root,
        &config_yaml(
            "sqlInclude: [\"sql/**/*.sql\"]\nunanalyzableSql: ignore\nrelations:\n  - {table: events, requireColumns: [account_id]}\n",
        ),
        std::slice::from_ref(&sql),
        &sources,
    )
    .unwrap();
    assert_eq!(ignored.len(), 3, "{ignored:?}");
    assert_eq!(ignored[0].line, 6);
    assert!(ignored[0].message.contains("does not constrain"));
    assert_eq!(ignored[1].line, 14);
    assert!(ignored[1].message.contains("does not constrain"));
    assert_eq!(ignored[2].line, 22);
    assert!(ignored[2].message.contains("does not constrain"));

    let failed = check_with_files_and_sources(
        &root,
        &config_yaml(
            "sqlInclude: [\"sql/**/*.sql\"]\nunanalyzableSql: fail\nrelations:\n  - {table: events, requireColumns: [account_id]}\n",
        ),
        std::slice::from_ref(&sql),
        &sources,
    )
    .unwrap();
    assert_eq!(failed.len(), 6, "{failed:?}");
    assert_eq!(failed[0].line, 2);
    assert!(failed[0].message.contains("unknown-relation-owner"));
    assert_eq!(failed[1].line, 6);
    assert!(failed[1].message.contains("does not constrain"));
    assert_eq!(failed[2].line, 10);
    assert!(failed[2].message.contains("unknown-relation-owner"));
    assert_eq!(failed[3].line, 14);
    assert!(failed[3].message.contains("does not constrain"));
    assert_eq!(failed[4].line, 17);
    assert!(failed[4].message.contains("unknown-relation-owner"));
    assert_eq!(failed[5].line, 22);
    assert!(failed[5].message.contains("does not constrain"));
}
