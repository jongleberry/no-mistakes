use super::{bind_allow_list, json_finding};
use crate::json_relation_ids::{compile_options, CompiledOptions, RuleOptions, RULE_ID};
use no_mistakes_postgres_engine::catalog::{RuntimeTableDeclaration, RuntimeTablePatterns};
use no_mistakes_postgres_engine::{
    extract_sql_statement_facts, AllowList, CatalogObjectRef, SchemaCatalog, SchemaState,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

fn compile(yaml: &str) -> CompiledOptions {
    let opts: RuleOptions = serde_yaml::from_str(yaml).unwrap();
    compile_options(&opts).unwrap()
}

fn eval_sql(
    file: &str,
    sql: &str,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
) -> Vec<RuleFinding> {
    let facts = extract_sql_statement_facts(sql);
    let slice = [facts];
    let allow = bind_allow_list(opts.allow.clone(), catalog, &[slice.as_slice()]);
    let allows = |table: &str, column: &str| {
        if column.is_empty() {
            allow
                .matching_objects([&CatalogObjectRef::Table(table.to_string())])
                .any(|matched| matched)
        } else {
            allow
                .matching_objects([
                    &CatalogObjectRef::Table(table.to_string()),
                    &CatalogObjectRef::Column {
                        table: table.to_string(),
                        column: column.to_string(),
                    },
                ])
                .any(|matched| matched)
        }
    };
    slice[0]
        .json_writes
        .iter()
        .filter_map(|write| json_finding(file, opts, catalog, write, &allows))
        .collect()
}

#[test]
fn table_allowances_keep_exact_schema_qualified_identity() {
    let sql = include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/db/schema-qualified.sql"
    );
    let partial =
        compile("idKeyPattern: 'Id$'\nallow: [{object: 'table:public', reason: reviewed}]");
    let findings = eval_sql("db/schema-qualified.sql", sql, &partial, None);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, RULE_ID);
    assert_eq!(
        findings[0].target.as_deref(),
        Some("column:public.orders.details")
    );

    let exact =
        compile("idKeyPattern: 'Id$'\nallow: [{object: 'table:public.orders', reason: reviewed}]");
    assert!(eval_sql("db/schema-qualified.sql", sql, &exact, None).is_empty());
}

#[test]
fn reports_unmapped_writes_and_accepts_same_row_mapped_foreign_key_writes() {
    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/schema.json"
    ))
    .unwrap();
    let opts = compile("idKeyPattern: '(^id$|Id$|_id$)'\nkeyColumnMap: {accountId: account_id}");

    let fail_sql = include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/db/fail.sql"
    );
    let findings = eval_sql("db/fail.sql", fail_sql, &opts, Some(&catalog));
    assert_eq!(
        findings
            .iter()
            .map(|f| (f.line, f.target.as_deref()))
            .collect::<Vec<_>>(),
        [
            (3, Some("column:orders.details")),
            (4, Some("column:orders.details")),
        ]
    );
    assert!(findings[0]
        .message
        .contains("write account_id with a foreign key"));

    let pass_sql = include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/mapped-fk/db/pass.sql"
    );
    assert!(eval_sql("db/pass.sql", pass_sql, &opts, Some(&catalog)).is_empty());
}

#[test]
fn positional_writes_fall_back_to_table_target_when_ordinals_are_missing() {
    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/schema-missing-ordinals.json"
    ))
    .unwrap();
    let opts = compile("idKeyPattern: 'Id$'\nkeyColumnMap: {accountId: account_id}");
    let sql = include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/missing-ordinals/db/positional-missing-ordinals.sql"
    );
    let findings = eval_sql(
        "db/positional-missing-ordinals.sql",
        sql,
        &opts,
        Some(&catalog),
    );
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].line, 2);
    assert_eq!(findings[0].target.as_deref(), Some("table:orders"));
    assert!(findings[0]
        .message
        .contains("positional column 1 of orders"));
}

#[test]
fn bind_allow_list_marks_ambiguous_dotted_column_selectors() {
    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/ambiguous-column-allow/schema.json"
    ))
    .unwrap();
    let sql = include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/ambiguous-column-allow/writes.sql"
    );
    let facts = extract_sql_statement_facts(sql);
    let slice = [facts];
    let opts = compile(
        "idKeyPattern: 'Id$'\nallow:\n  - {object: 'column:orders.Amount.count', reason: ambiguous}\n  - {object: 'column:orders.Unique.trailing.', reason: unique}",
    );
    let bound: AllowList = bind_allow_list(opts.allow.clone(), Some(&catalog), &[slice.as_slice()]);
    assert!(bound.column_selector_is_ambiguous(0));
    assert!(!bound.column_selector_is_ambiguous(1));
}

#[test]
fn positional_writes_on_runtime_tables_use_template_ordinals_for_allow_and_table_targets() {
    let schema = include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/runtime-tables/schema.sql"
    );
    let facts = no_mistakes_postgres_sql::extract_migration_facts(schema);
    let state = SchemaState::from_named_files(&[("schema.sql", &facts)]);
    let mut catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let patterns = RuntimeTablePatterns::compile(&[RuntimeTableDeclaration {
        pattern: r"public\.mix_[0-9]{2}".into(),
        template: "public.mix_template".into(),
    }])
    .unwrap();
    catalog.bind_runtime_tables(&patterns);

    let sql = include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/runtime-tables/writes.sql"
    );
    let unallowed = compile("idKeyPattern: 'Id$'");
    let findings = eval_sql("writes.sql", sql, &unallowed, Some(&catalog));
    let lines: Vec<_> = findings
        .iter()
        .map(|f| (f.line, f.target.as_deref()))
        .collect();
    assert!(
        lines.contains(&(1, Some("table:public.mix_01"))),
        "{lines:?}"
    );
    assert!(
        lines.contains(&(2, Some("table:public.mix_02"))),
        "{lines:?}"
    );
    assert!(
        lines.contains(&(4, Some("column:mix_04.notes"))),
        "existing table mix_04 uses its own ordinal column notes: {lines:?}"
    );
    assert!(
        lines.contains(&(5, Some("table:public.archive"))),
        "{lines:?}"
    );

    let allowed = compile(
        "idKeyPattern: 'Id$'\nallow:\n  - {object: 'column:public.mix_01.details', reason: template ordinal matches}\n  - {object: 'column:public.mix_04.details', reason: mix_04 lacks details column}",
    );
    let after = eval_sql("writes.sql", sql, &allowed, Some(&catalog));
    let remaining: Vec<_> = after.iter().map(|f| f.line).collect();
    assert!(
        !remaining.contains(&1),
        "public.mix_01.details should be allowed via runtime template"
    );
    assert!(
        remaining.contains(&4),
        "public.mix_04 uses notes rather than details"
    );
}

#[test]
fn unresolved_qualified_targets_keep_schema_and_do_not_borrow_fk_ordinals_or_allowances() {
    let bare = SchemaCatalog::from_json(
        r#"{"formatVersion": 2, "coverage": "complete",
            "tables": {
                "accounts": {"columns": {"id": {"dataType": "uuid"}}},
                "orders": {
                    "columns": {
                        "id": {"dataType": "uuid", "ordinalPosition": 1},
                        "account_id": {"dataType": "uuid", "ordinalPosition": 2},
                        "details": {"dataType": "jsonb", "ordinalPosition": 3}
                    },
                    "foreignKeys": {
                        "orders_account_fkey": {
                            "columns": ["account_id"],
                            "referencedTable": "accounts",
                            "referencedColumns": ["id"]
                        }
                    }
                }
            }}"#,
    )
    .unwrap();
    let opts = compile(
        "idKeyPattern: 'Id$'\nkeyColumnMap: {accountId: account_id}\nallow:\n  - {object: 'column:orders.details', reason: reviewed}\n  - {object: 'table:orders', reason: reviewed}",
    );
    let details_missing =
        "UPDATE missing.orders AS o SET details = jsonb_build_object('accountId', $1)";
    let fk_missing =
        "UPDATE missing.orders AS o SET account_id = $1, details = jsonb_build_object('accountId', $1)";
    let positional_missing =
        "INSERT INTO missing.orders VALUES ($1, $2, '{\"accountId\":\"a1\"}'::jsonb)";
    let bare_findings = eval_sql("writes.sql", details_missing, &opts, Some(&bare));
    assert_eq!(
        bare_findings[0].target.as_deref(),
        Some("column:missing.orders.details")
    );
    let fk_findings = eval_sql("writes.sql", fk_missing, &opts, Some(&bare));
    assert_eq!(
        fk_findings[0].target.as_deref(),
        Some("column:missing.orders.details")
    );
    let pos_findings = eval_sql("writes.sql", positional_missing, &opts, Some(&bare));
    assert_eq!(
        pos_findings[0].target.as_deref(),
        Some("table:missing.orders")
    );
    assert!(pos_findings[0]
        .message
        .contains("positional column 3 of missing.orders"));

    let allow_missing = compile(
        "idKeyPattern: 'Id$'\nkeyColumnMap: {accountId: account_id}\nallow: [{object: 'column:missing.orders.details', reason: reviewed}]",
    );
    assert!(eval_sql("writes.sql", details_missing, &allow_missing, Some(&bare)).is_empty());

    let explicit_public = SchemaCatalog::from_json(
        r#"{"formatVersion": 2, "coverage": "complete", "schema": "public",
            "tables": {
                "accounts": {"columns": {"id": {"dataType": "uuid"}}},
                "orders": {
                    "columns": {
                        "id": {"dataType": "uuid", "ordinalPosition": 1},
                        "account_id": {"dataType": "uuid", "ordinalPosition": 2},
                        "details": {"dataType": "jsonb", "ordinalPosition": 3}
                    },
                    "foreignKeys": {
                        "orders_account_fkey": {
                            "columns": ["account_id"],
                            "referencedTable": "accounts",
                            "referencedColumns": ["id"]
                        }
                    }
                }
            }}"#,
    )
    .unwrap();
    let fk_public =
        "UPDATE public.orders AS o SET account_id = $1, details = jsonb_build_object('accountId', $1)";
    assert!(eval_sql("writes.sql", fk_public, &opts, Some(&explicit_public)).is_empty());
    assert_eq!(
        eval_sql("writes.sql", fk_missing, &opts, Some(&explicit_public))[0]
            .target
            .as_deref(),
        Some("column:missing.orders.details")
    );
}
