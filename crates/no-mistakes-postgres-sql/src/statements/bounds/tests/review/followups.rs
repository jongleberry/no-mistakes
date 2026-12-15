use super::shape;

#[test]
fn stored_arrays_do_not_inherit_their_rows_bound() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/stored-array.sql"
    ));
    assert_eq!(
        shape(sql),
        [
            "update: accounts[id=stored-array#[1]] orders[id=value]",
            "update: accounts[id=stored-array#[1]] orders[id=value]",
            "delete: accounts[id=value]",
            "delete: accounts[id=value]",
            "update: accounts[id=#1] orders[id=value account_id=#0]",
        ]
    );
}

#[test]
fn positional_alias_facts_preserve_syntactic_pins() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/column-alias-list.sql"
    ));
    assert_eq!(
        shape(sql),
        [
            "select: accounts[id=value]",
            "select: accounts[id=value]",
            "select: accounts[id=#1] orders[account_id=#0 id=value]",
            "select: accounts[id=#1] orders[id=#0 id=value]",
            "select: accounts[id=(orders)]",
        ]
    );
}

#[test]
fn table_arms_use_the_recovered_source_spelling() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/table-quoting.sql"
    ));
    assert_eq!(
        shape(sql),
        [
            "select: () (\"Order Items\")",
            "select: () (public.\"Order Items\")",
            "select: () (())",
            "select: () (accounts)",
            "select: () (\"Accounts\")",
            "select: () (accounts)",
            "select: () (\"Accounts\")",
        ]
    );
}

#[test]
fn server_state_set_returning_functions_stay_opaque_in_from() {
    for call in [
        "pg_ls_dir('/tmp')",
        "pg_listening_channels()",
        "ts_stat($1)",
    ] {
        assert_eq!(shape(&format!("SELECT 1 FROM {call}")), ["select: opaque"]);
    }
}

#[test]
fn temporary_relation_identity_tracks_source_statement_order() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/temporary-relations.sql"
    ));
    let shapes = shape(sql);
    assert_eq!(shapes[0], "select: accounts");
    assert_eq!(shapes[1], "select: opaque");
    assert_eq!(shapes[2], "select: opaque");
    assert_eq!(shapes[3], "select: opaque");
    assert_eq!(shapes[4], "select: public.accounts");
    assert_eq!(shapes[6], "select: accounts");
}

#[test]
fn known_source_outputs_resolve_bare_columns_before_outer_pins() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/projected-columns.sql"
    ));
    let shapes = shape(sql);
    assert!(shapes[..5].iter().all(|shape| shape == "delete: accounts"));
    assert!(shapes[5..8].iter().all(|shape| shape.contains("[id=")));
    assert_eq!(shapes[8], "delete: accounts");
}

#[test]
fn table_column_aliases_defer_unlisted_names_to_the_catalog() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/correlated-table-column-aliases.sql"
    ));
    let statements = super::facts(sql);
    assert_eq!(statements.len(), 2);
    let pins = statements
        .iter()
        .map(|statement| &statement.query.items[statement.target.unwrap()].pins)
        .collect::<Vec<_>>();
    assert!(pins[0][0].reads.is_empty());
    let read = &pins[1][0].reads[0];
    assert_eq!(read.column, "id");
    assert_eq!(read.tables[0].name, "pg_catalog.pg_namespace");
    assert_eq!(
        read.tables[0].column_aliases,
        ["namespace_oid", "name", "owner_id", "acl"]
    );
}

#[test]
fn projected_source_aliases_set_arms_and_unknown_functions_preserve_ownership() {
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/projected-column-variants.sql"));
    let shapes = shape(sql);
    assert_eq!(shapes.len(), 12);
    assert!(shapes[..9]
        .iter()
        .chain(&shapes[10..])
        .all(|shape| shape.contains("[id=")));
    assert_eq!(shapes[9], "delete: accounts");
}

#[test]
fn pg_temp_into_and_create_track_bare_temporary_identity() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/temporary-qualified.sql"
    ));
    assert_eq!(
        shape(sql),
        [
            "select: capped orders",
            "select: opaque",
            "select: opaque",
            "select: accounts",
            "select: opaque",
            "select: accounts",
            "select: capped orders",
            "select: accounts"
        ]
    );
}

#[test]
fn unnest_without_a_column_alias_exposes_its_function_or_alias_name() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/projected-unnest.sql"
    ));
    let shapes = shape(sql);
    assert_eq!(shapes.len(), 6);
    assert!(shapes[..4].iter().all(|shape| shape == "delete: accounts"));
    assert!(shapes[4..].iter().all(|shape| shape.contains("[id=")));
}

#[test]
fn qualified_scalar_functions_and_unknown_record_layouts_preserve_ownership() {
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/projected-column-coverage.sql"));
    let shapes = shape(sql);
    assert_eq!(shapes.len(), 7);
    assert_eq!(shapes[0], "delete: accounts");
    assert!(shapes[1].contains("[id="));
    assert_eq!(shapes[2..5], ["delete: accounts"; 3]);
    assert!(shapes[5].contains("[id="));
    assert_eq!(shapes[6], "delete: accounts");
}

#[test]
fn qualified_unnest_keeps_scalar_and_composite_layouts_distinct() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/catalog/qualified-unnest-layout.sql"
    ));
    let shapes = shape(sql);
    assert_eq!(shapes.len(), 10);
    assert_eq!(shapes[0], "delete: accounts");
    assert!(shapes[1].contains("[id="), "{shapes:?}");
    assert_eq!(shapes[2..6], ["delete: accounts"; 4], "{shapes:?}");
    assert!(
        shapes[6..8].iter().all(|shape| shape.contains("[id=")),
        "{shapes:?}"
    );
    assert_eq!(shapes[8..], ["delete: accounts"; 2], "{shapes:?}");
}

#[test]
fn json_each_table_factors_bind_key_and_value_columns_in_correlated_sources() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/review-json-each.sql"
    ));
    let shapes = shape(sql);
    let len = shapes.len();
    assert!(shapes[len - 4].contains("[key="), "{shapes:?}");
    assert_eq!(shapes[len - 3], "delete: accounts");
    assert!(shapes[len - 2].contains("[value="), "{shapes:?}");
    assert_eq!(shapes[len - 1], "delete: accounts");
}

#[test]
fn named_path_arguments_keep_outer_id_correlated_across_a_default() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/review-named-json-path.sql"
    ));
    assert_eq!(shape(sql), ["delete: accounts"]);
}

#[test]
fn table_function_arguments_resolve_before_the_function_output_is_visible() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/catalog/function-argument-scope.sql"
    ));
    let shapes = shape(sql);
    assert_eq!(shapes.len(), 13);
    assert_eq!(shapes[..3], ["delete: accounts"; 3], "{shapes:?}");
    assert!(
        shapes[3..5].iter().all(|shape| shape.contains("[id=")),
        "{shapes:?}"
    );
    assert_eq!(shapes[5], "delete: accounts", "{shapes:?}");
    assert_eq!(shapes[6], "delete: accounts", "{shapes:?}");
    assert!(shapes[7].contains("[id="), "{shapes:?}");
    assert_eq!(shapes[8], "delete: accounts", "{shapes:?}");
    assert!(shapes[9].contains("[id="), "{shapes:?}");
    assert_eq!(shapes[10..12], ["delete: accounts"; 2], "{shapes:?}");
    assert!(shapes[12].contains("[id="), "{shapes:?}");
}

#[test]
fn parenthesized_srf_row_wildcards_do_not_credit_result_limit() {
    let expected = shape("SELECT unnest(items.pairs) FROM items LIMIT 10");
    assert_eq!(expected, ["select: items opaque"]);
    assert_eq!(
        shape("SELECT (unnest(items.pairs)).* FROM items LIMIT 10"),
        expected
    );
    assert_eq!(
        shape("SELECT (items.pair).* FROM items LIMIT 10"),
        ["select: capped items"]
    );
}
