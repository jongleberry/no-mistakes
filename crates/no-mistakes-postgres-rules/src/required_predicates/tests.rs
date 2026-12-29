use super::*;
macro_rules! predicate_input {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-required-predicates/unit-fixture/",
            $name
        ))
    };
}
pub(super) fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    compile_with_scope(opts, || Ok(())).map(|(_, policy)| policy)
}
#[test]
fn embedded_and_unanalyzable_options_compile() {
    let compiled = compile_options(&Options {
        import_specifier: "@other/db".into(),
        executor_names: vec!["run".into()],
        unanalyzable_sql: "ignore".into(),
        relations: vec![RelationOption {
            table: "topics".into(),
            require: vec!["parent_id IS NOT NULL".into()],
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    assert!(!compiled.fail_unanalyzable);
    assert_eq!(compiled.embedded.import_specifier, "@other/db");
    assert_eq!(compiled.embedded.executor_names, ["run"]);
    assert!(
        compile_options(&Options {
            unanalyzable_sql: "fail".into(),
            ..Default::default()
        })
        .unwrap()
        .fail_unanalyzable
    );
}

#[test]
fn rejects_unknown_unanalyzable_sql() {
    let error = compile_options(&Options {
        unanalyzable_sql: "fial".into(),
        ..Default::default()
    })
    .err()
    .expect("mode");
    assert!(error.to_string().contains("unanalyzableSql"), "{error}");
}

#[test]
fn dropped_partition_skip_avoids_missing_key_finding() {
    use no_mistakes_postgres_engine::catalog::supplement::{
        supplement_from_value, CatalogTreatment,
    };
    use no_mistakes_postgres_engine::SchemaState;
    use no_mistakes_postgres_sql::extract_migration_facts;

    let sql = predicate_input!("events-range.sql");
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let supplement = supplement_from_value(
        &state,
        Some("public"),
        serde_json::from_str(predicate_input!("skipped-partition.json")).unwrap(),
    )
    .unwrap();
    let catalog = supplement.project(CatalogTreatment::Skip).unwrap();
    assert!(catalog.skipped().dropped_partition("events"));
    let compiled = compile_options(&Options {
        schema_catalog_path: "schema.json".into(),
        partition_keys: "require".into(),
        ..Default::default()
    })
    .unwrap();
    let findings = scan::catalog::catalog_findings("schema.json", &catalog, &compiled);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn inner_scope_and_absent_catalog_resolve_pending_and_unresolved_aliases() {
    use no_mistakes_postgres_engine::{SchemaCatalog, SchemaState};
    use no_mistakes_postgres_sql::{extract_migration_facts, extract_sql_statement_facts};

    let sql = predicate_input!("inner-scope.sql");
    let stmts = extract_sql_statement_facts(sql);
    let rels = &stmts.selects[0].relations;

    let absent = scan::columns::effective_columns(rels, 1, None);
    assert!(absent.uncertain.contains("account_id"));

    let full_ddl = extract_migration_facts(predicate_input!("full-catalog.sql"));
    let full_cat = SchemaCatalog::from_schema_state(
        &SchemaState::from_named_files(&[("01.sql", &full_ddl)]),
        Some("public"),
    )
    .unwrap();
    let resolved = scan::columns::effective_columns(rels, 1, Some(&full_cat));
    assert!(resolved.present.contains("tenant_id"));
    assert!(resolved.present.contains("account_id"));

    let alias_sql = predicate_input!("unresolved-alias.sql");
    let alias_stmts = extract_sql_statement_facts(alias_sql);
    let partial_ddl = extract_migration_facts(predicate_input!("partial-catalog.sql"));
    let partial_cat = SchemaCatalog::from_schema_state(
        &SchemaState::from_named_files(&[("01.sql", &partial_ddl)]),
        Some("public"),
    )
    .unwrap();
    let unresolved =
        scan::columns::effective_columns(&alias_stmts.selects[0].relations, 1, Some(&partial_cat));
    assert!(unresolved.unresolved_alias);
    assert!(unresolved.uncertain.contains("extra"));
    assert!(unresolved.uncertain.contains("tenant_id"));
}
#[test]
fn new_options_reject_invalid_values() {
    let cases = [
        (
            "executorOptionProperties: [query]\n",
            "option executorOptionProperties: unsupported",
        ),
        (
            "executorOptionProperties: []\n",
            "option executorOptionProperties: unsupported",
        ),
        (
            "partitionKeys: sideways\n",
            "option partitionKeys: expected require or off",
        ),
        (
            "relations:\n  - {table: orders, requireColumns: ['']}\n",
            "option requireColumns: empty column name",
        ),
        (
            "relations:\n  - {table: orders, requireColumns: [orders.account_id]}\n",
            "option requireColumns: expected a column identifier",
        ),
        (
            "relations:\n  - {table: orders, requireColumns: [tenantId]}\n",
            "write '\"tenantId\"' to match the quoted name or 'tenantid' to match lowercase",
        ),
        (
            "relations:\n  - {table: orders, requireColumns: [KEY]}\n",
            "write '\"KEY\"' to match the quoted name or 'key' to match lowercase",
        ),
        (
            "partitionKeys: require\nschemaCatalogPath: schema.json\npartitionKeyExemptions:\n  - {table: '', reason: reviewed}\n",
            "option partitionKeyExemptions: empty table name",
        ),
        (
            "partitionKeys: require\nschemaCatalogPath: schema.json\nallow:\n  - {object: '', reason: reviewed}\n",
            "option allow: empty object",
        ),
        (
            "partitionKeys: require\nschemaCatalogPath: schema.json\npartitionKeyExemptions:\n  - {table: events, reason: ''}\n",
            "option partitionKeyExemptions: empty reason",
        ),
        (
            "partitionKeys: require\nschemaCatalogPath: schema.json\npartitionKeyExemptions:\n  - {table: events, reason: a}\n  - {table: Events, reason: b}\n",
            "option partitionKeyExemptions: duplicate entry",
        ),
        (
            "partitionKeys: require\nschemaCatalogPath: schema.json\nallow:\n  - {object: table:events, reason: ''}\n",
            "option allow: empty reason",
        ),
        (
            "partitionKeys: require\nschemaCatalogPath: schema.json\nallow:\n  - {object: table:events, reason: a}\n  - {object: table:events, reason: b}\n",
            "option allow: duplicate entry",
        ),
    ];
    for (yaml, needle) in cases {
        let Err(error) = compile_options(&serde_yaml::from_str::<Options>(yaml).unwrap()) else {
            panic!("{yaml} compiled");
        };
        assert!(error.to_string().contains(needle), "{yaml} {error}");
    }
    let compiled = compile_options(&Options {
        relations: vec![RelationOption {
            table: "orders".into(),
            require_columns: vec!["account_id".into(), "\"tenantId\"".into()],
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    let parsed: Vec<_> = compiled.relations[0]
        .require_columns
        .iter()
        .map(|column| (column.configured.as_str(), column.name.as_str()))
        .collect();
    assert_eq!(
        parsed,
        [("account_id", "account_id"), ("\"tenantId\"", "tenantId")]
    );
}
#[test]
fn preserves_configured_table() {
    let compiled = compile_options(&Options {
        relations: vec![RelationOption {
            table: "topics".into(),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    assert_eq!(compiled.relations[0].table, "topics");
}
