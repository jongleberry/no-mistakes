use super::SqlCatalogUsage;
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

#[test]
fn usage_distinguishes_wrapped_queries_positional_writes_and_table_functions() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-reference-forms.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    for table in [
        "planned_items",
        "prepared_items",
        "cursor_items",
        "positional_items",
        "actual_items",
    ] {
        assert!(usage.relations.contains(table), "missing {table}");
    }
    for column in ["item", "id", "payload", "ref"] {
        assert!(usage.columns.contains(column), "missing {column}");
    }
    assert!(usage.positional_writes.contains("positional_items"));
    assert!(usage.writes.is_empty());
    assert!(usage.functions.contains("public.independent_items"));
    assert!(!usage.relations.contains("public.independent_items"));
    assert!(!usage.relations.contains("public.function_with_subquery"));
}

#[test]
fn whole_row_usage_distinguishes_join_aliases_and_expression_wildcards() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-whole-row-expressions.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let observed: Vec<_> = statements
        .iter()
        .map(|statement| {
            !SqlCatalogUsage::collect(std::slice::from_ref(statement))
                .wildcard_relations
                .is_empty()
        })
        .collect();
    assert_eq!(observed, [true, false, true, false]);
}

#[test]
fn usage_records_copy_direction_custom_types_join_columns_and_routine_reads() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-copies-and-routines.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect_with_routines(&statements).unwrap();
    assert!(usage
        .writes
        .contains(&("public.imports".into(), "ExternalId".into())));
    assert!(!usage
        .writes
        .iter()
        .any(|(table, _)| table == "public.exports"));
    for column in [
        "key",
        "detail_key",
        "parent_key",
        "message_id",
        "import_id",
        "export_id",
    ] {
        assert!(usage.columns.contains(column), "missing {column}");
    }
    assert!(usage.enums.contains("app.payload_type"));
    assert!(usage.wildcard_relations.contains("public.whole_export"));
    assert!(usage.positional_writes.contains("public.whole_import"));
}

#[test]
fn usage_falls_back_when_procedural_routine_reads_cannot_be_verified() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-procedural-routine.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    assert!(SqlCatalogUsage::collect_with_routines(&statements).is_none());
}

#[test]
fn cte_names_and_wildcards_resolve_in_their_own_query_scopes() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-cte-scopes.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let cases = [
        (&["public.shadow", "shadow"][..], &[][..]),
        (
            &["public.\"Shadow\"", "retained"][..],
            &["public.\"Shadow\""][..],
        ),
        (&["starts"][..], &[][..]),
        (
            &["child", "parent", "untouched"][..],
            &["child", "parent"][..],
        ),
        (
            &["first_source", "second_source"][..],
            &["first_source"][..],
        ),
        (&["update_source", "updated"][..], &["updated"][..]),
        (&["parent", "untouched"][..], &["parent"][..]),
    ];
    assert_eq!(statements.len(), cases.len());
    for (statement, (relations, wildcards)) in statements.iter().zip(cases) {
        let usage = SqlCatalogUsage::collect(std::slice::from_ref(statement));
        assert_eq!(
            usage
                .relations
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            relations,
            "{statement}"
        );
        assert_eq!(
            usage
                .wildcard_relations
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            wildcards,
            "{statement}"
        );
    }
}

#[test]
fn returning_and_nested_relation_bindings_track_only_visible_catalog_relations() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-returning-and-bindings.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    assert_eq!(
        usage
            .wildcard_relations
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "public.cutoffs",
            "public.expired",
            "public.received",
            "public.source_rows",
            "public.table_reads"
        ],
    );
    assert!(usage.relations.contains("public.table_origin"));
    assert!(usage.relations.contains("base_rows"));
    assert!(usage.relations.contains("public.incoming"));
    assert!(!usage.relations.contains("table_shadow"));
    assert!(!usage.relations.contains("app.make_rows"));
    assert!(usage.functions.contains("app.make_rows"));
    assert!(usage.enums.contains("app.item"));
}

#[test]
fn static_sql_function_bodies_produce_reads_while_c_functions_have_no_sql_ast() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-static-routine-forms.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect_with_routines(&statements).unwrap();
    assert_eq!(
        usage.columns.iter().map(String::as_str).collect::<Vec<_>>(),
        ["atomic_id", "expression_id"],
    );
    assert_eq!(
        usage
            .relations
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["app.atomic_rows", "app.expression_rows"],
    );
}

#[test]
fn join_using_reads_and_output_aliases_are_classified_by_statement() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-join-using-and-aliases.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let columns: Vec<Vec<String>> = statements
        .iter()
        .map(|statement| {
            SqlCatalogUsage::collect(std::slice::from_ref(statement))
                .columns
                .into_iter()
                .collect()
        })
        .collect();
    assert_eq!(columns[0], ["update_join_key"]);
    assert_eq!(columns[1], ["delete_join_key"]);
    assert_eq!(columns[2], ["id"]);
    assert_eq!(columns[3], ["id", "output_alias"]);
    assert_eq!(columns[4], ["id", "shadowed"]);
    assert_eq!(columns[5], ["id"]);
}

#[test]
fn prepare_parameter_types_and_execute_arguments_are_usage() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-prepared-execute.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    assert!(usage.enums.contains("app.prepared_kind"));
    assert!(usage.enums.contains("app.executed_kind"));
    assert!(usage.relations.contains("exec_rows"));
    assert!(usage.columns.contains("exec_col"));
    assert!(!usage.relations.contains("typed_lookup"));
    assert!(!usage.functions.contains("typed_lookup"));
}

#[test]
fn merge_distinct_table_function_and_alias_forms_are_classified() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-merge-distinct-and-table-functions.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage: Vec<SqlCatalogUsage> = statements
        .iter()
        .map(|statement| SqlCatalogUsage::collect(std::slice::from_ref(statement)))
        .collect();
    let has = |index: usize, name: &str| usage[index].wildcard_relations.contains(name);
    assert!(has(0, "targets") && has(0, "source_rows"));
    assert!(has(1, "targets") && !has(1, "source_rows"));
    assert!(!usage[2].columns.contains("distinct_alias"));
    assert!(!usage[3].columns.contains("length") && usage[3].columns.contains("payload"));
    assert!(has(4, "targets") && has(5, "targets"));
    assert!(!usage[6].columns.contains("label_arg"));
    assert!(!usage[7].columns.contains("label_arg"));
    assert!(usage[8].columns.contains("key_expr"));
    assert!(has(9, "targets"));
    assert!(usage[10].enums.contains("app.record_kind"));
    assert!(!has(11, "targets"));
    assert!(usage[12].functions.contains("public.normalize_payload"));
    assert!(usage[13].columns.contains("merge_key"));
    assert!(has(14, "targets"));
    assert!(has(15, "targets"));
}

#[test]
fn usage_reads_procedure_bodies_and_function_argument_defaults() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-procedure-and-argument-defaults.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect_with_routines(&statements).unwrap();
    assert!(usage.relations.contains("public.procedure_jobs"));
    assert!(usage.columns.contains("procedure_payload"));
    assert!(usage.functions.contains("public.normalize_payload"));
    assert!(usage.functions.contains("public.procedure_default"));
    assert!(usage.functions.contains("public.consume"));
}

#[test]
fn an_explicit_json_table_alias_shadows_an_outer_alias() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-json-table-alias.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    assert!(usage.wildcard_relations.is_empty());
}

#[test]
fn an_explicit_xml_table_alias_shadows_an_outer_alias() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-xml-table-alias.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    assert!(usage.wildcard_relations.is_empty());
}

#[test]
fn an_unaliased_unnest_binds_its_implicit_name() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-unnest-implicit-name.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    assert!(usage.wildcard_relations.is_empty());
}

#[test]
fn a_join_using_alias_shadows_an_outer_alias() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-join-using-alias.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    assert!(usage.wildcard_relations.is_empty());
}

#[test]
fn routine_signature_types_count_as_enum_usage() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-routine-signature-enums.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect_with_routines(&statements).unwrap();
    assert!(usage.enums.contains("public.job_status"));
    assert!(usage.enums.contains("public.job_priority"));
}

#[test]
fn a_parenthesized_order_by_output_alias_is_not_a_column_read() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-parenthesized-order-alias.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    assert!(usage.columns.contains("id"));
    assert!(!usage.columns.contains("payload"));
}

#[test]
fn create_as_select_reads_and_returns_table_enums_count_as_usage() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-create-as-select-and-returns-table.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect_with_routines(&statements).unwrap();
    assert!(usage.columns.contains("created_view_column"));
    assert!(usage.columns.contains("snapshot_column"));
    assert!(usage.relations.contains("public.view_source_jobs"));
    assert!(usage.relations.contains("public.snapshot_source_jobs"));
    assert!(usage.enums.contains("public.table_state"));
}

#[test]
fn unaliased_xmltable_and_json_table_bind_their_implicit_names() {
    for sql in [
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-xml-table-implicit-name.sql"
        )),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-json-table-implicit-name.sql"
        )),
    ] {
        let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
        let usage = SqlCatalogUsage::collect(&statements);
        assert!(usage.wildcard_relations.is_empty(), "{sql}");
    }
}
