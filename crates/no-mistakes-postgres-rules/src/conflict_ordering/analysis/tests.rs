use super::*;
use no_mistakes_postgres_engine::{CanonicalIndex, CanonicalOrderKey};
use no_mistakes_postgres_sql::SqlInsertSourceShape;

fn contains_insert(sql: &str) -> bool {
    super::sql::contains_keyword(sql, "insert")
}

#[test]
fn helper_branches_preserve_order_metadata_and_alias_fallbacks() {
    let expected = vec![CanonicalOrderKey {
        expression: "tenant_id".to_string(),
        ascending: false,
        nulls_first: true,
    }];
    assert_eq!(order::display_keys(&expected), "tenant_id DESC NULLS FIRST");

    let shape = SqlInsertSourceShape {
        order_aliases: std::collections::BTreeMap::from([(
            "tenant".to_string(),
            "tenant_id".to_string(),
        )]),
        ..Default::default()
    };
    let resolved = order::resolve_references(
        &[
            CanonicalOrderKey {
                expression: "tenant".to_string(),
                ascending: false,
                nulls_first: true,
            },
            CanonicalOrderKey {
                expression: "id".to_string(),
                ascending: true,
                nulls_first: false,
            },
        ],
        &shape,
    );
    assert_eq!(resolved[0].expression, "tenant_id");
    assert_eq!(resolved[1].expression, "id");

    let index = CanonicalIndex {
        ordering_supported: true,
        immediate: true,
        name: "items_key".to_string(),
        constraint_backed: false,
        keys: expected.clone(),
        predicate: None,
    };
    assert!(target_matches_catalog(&["tenant_id".to_string()], &index));
    assert!(!target_matches_catalog(&["id".to_string()], &index));
    assert!(!target_matches_catalog(
        &["tenant_id".to_string(), "id".to_string()],
        &index
    ));

    assert!(order::expected_source_order(
        &index,
        &SqlInsertSourceShape {
            multi_row: true,
            ..Default::default()
        }
    )
    .is_none());
    // `tenant_id` is absent from the projections, so it takes its default in every row.
    let expected = order::expected_source_order(
        &index,
        &SqlInsertSourceShape {
            multi_row: true,
            projections: Some(std::collections::BTreeMap::from([(
                "id".to_string(),
                "source_id".to_string(),
            )])),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(expected.len(), 1);
    assert_eq!(expected[0].expression, "NULL");
    assert!(contains_insert_conflict(
        "INSERT INTO items ON CONFLICT DO NOTHING"
    ));
    assert!(!contains_insert_conflict("INSERT INTO items"));
    assert!(contains_insert("insert into items"));
    assert!(!contains_insert("reinsertion"));
}

#[test]
fn token_detection_and_statement_splitting_ignore_quoted_text_and_comments() {
    let sql = "-- INSERT should not start a statement\n\
/* ON CONFLICT; */\n\
SELECT 'INSERT; ON CONFLICT', $$INSERT; ON CONFLICT$$;\n\
INSERT INTO items (id) SELECT id FROM input ON CONFLICT (id) DO NOTHING;\n\
-- deadlock-safe\n\
INSERT INTO items (id) SELECT id FROM input;";

    assert!(contains_insert(sql));
    assert!(contains_insert_conflict(sql));
    assert!(!contains_insert("SELECT 'INSERT' /* INSERT */"));
    assert!(!contains_insert_conflict(
        "SELECT 'INSERT ON CONFLICT' /* ON CONFLICT */"
    ));

    let statements = sql_statements(sql);
    assert_eq!(statements.len(), 3, "{statements:#?}");
    assert_eq!(statements[0].0, 3);
    assert!(statements[0].1.contains("$$INSERT; ON CONFLICT$$"));
    assert_eq!(statements[1].0, 4);
    assert_eq!(statements[2].0, 6);
}

#[test]
fn statement_lexer_covers_postgres_quoted_and_unterminated_shapes() {
    let sql = "SELECT \"semi;\"\"colon\", $body$tagged;$body$;\n\
/* outer; /* nested; */ still outer; */ SELECT 'escaped\\'; value';";
    let statements = sql_statements(sql);
    assert_eq!(statements.len(), 2, "{statements:#?}");
    assert_eq!(statements[1].0, 2);

    for unterminated in [
        "SELECT 'INSERT; ON CONFLICT",
        "SELECT \"INSERT; ON CONFLICT",
        "SELECT $body$INSERT; ON CONFLICT",
        "SELECT /* INSERT; ON CONFLICT",
    ] {
        assert!(!contains_insert_conflict(unterminated), "{unterminated}");
        assert_eq!(sql_statements(unterminated).len(), 1);
    }
    assert_eq!(sql_statements("SELECT $body INSERT; ON CONFLICT").len(), 2);
}

fn catalog(scenario: &str) -> SchemaCatalog {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/conflict-ordering/cases")
        .join(scenario)
        .join("schema.json");
    SchemaCatalog::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn key(expression: &str) -> CanonicalOrderKey {
    CanonicalOrderKey {
        expression: expression.to_string(),
        ascending: true,
        nulls_first: false,
    }
}

#[test]
fn catalog_unique_keys_decide_whether_equalities_pin_one_row() {
    let catalog = catalog("fail-single-row-lookalikes");
    let columns = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert!(catalog.columns_pin_one_row("orders", &columns(&["id"])));
    assert!(catalog.columns_pin_one_row("orders", &columns(&["ID", "total"])));
    assert!(catalog.columns_pin_one_row("order_lines", &columns(&["line_no", "order_id"])));
    assert!(!catalog.columns_pin_one_row("order_lines", &columns(&["order_id"])));
    assert!(!catalog.columns_pin_one_row("orders", &columns(&["total"])));
    // A partial unique index only covers some rows; an unknown table proves nothing.
    assert!(!catalog.columns_pin_one_row("drafts", &columns(&["id"])));
    assert!(!catalog.columns_pin_one_row("missing", &columns(&["id"])));
    assert!(!catalog.columns_pin_one_row("orders", &[]));
}

#[test]
fn joined_unique_keys_propagate_pins_to_a_fixpoint() {
    let catalog = catalog("fail-single-row-lookalikes");
    let pins = |select: &str| {
        let sql = format!(
            "INSERT INTO order_archive (order_id, total) {select} ON CONFLICT (order_id) DO NOTHING"
        );
        let insert = no_mistakes_postgres_sql::analyze_conflict_inserts(&sql)
            .unwrap()
            .remove(0);
        order::pins_one_row(&insert, &catalog)
    };
    // Both join directions: orders -> order_lines and order_lines -> orders.
    assert!(pins(
        "SELECT o.id, l.total FROM orders o JOIN order_lines l ON l.order_id = o.id WHERE o.id = $1 AND l.line_no = $2"
    ));
    assert!(pins(
        "SELECT o.id, l.total FROM orders o JOIN order_lines l ON o.id = l.order_id WHERE l.order_id = $1 AND l.line_no = $2"
    ));
    // Transitive constant equality through an unproven relation before row uniqueness resolves.
    assert!(pins(
        "SELECT o.id, l.total FROM orders o JOIN order_lines l ON o.id = l.order_id AND l.line_no = o.line_no WHERE l.order_id = $1"
    ));
    // Self-join on a unique key.
    assert!(pins(
        "SELECT a.id, b.total FROM orders a JOIN orders b ON b.id = a.parent_id WHERE a.id = $1"
    ));
    // Controls that must stay multi-row.
    assert!(!pins(
        "SELECT o.id, l.total FROM orders o JOIN order_lines l ON l.order_id = o.id WHERE o.id = $1"
    ));
    assert!(!pins(
        "SELECT o.id, l.total FROM orders o JOIN order_lines l ON l.order_id = o.id WHERE o.total = $1 AND l.line_no = $2"
    ));
    assert!(!pins(
        "SELECT o.id, l.total FROM orders o LEFT JOIN order_lines l ON l.order_id = o.id WHERE o.id = $1 AND l.line_no = $2"
    ));
    assert!(!pins(
        "SELECT o.id, l.total FROM orders o JOIN order_lines l ON l.order_id = o.id WHERE (o.id = $1 OR o.id = $2) AND l.line_no = $3"
    ));
    assert!(!pins(
        "SELECT o.id, d.total FROM orders o JOIN drafts d ON d.id = o.id WHERE o.id = $1"
    ));
}

#[test]
fn positional_references_resolve_through_the_select_list() {
    let source = SqlInsertSourceShape {
        select_list: Some(vec!["i.id".to_string(), "lower(i.note)".to_string()]),
        ..Default::default()
    };
    let resolved =
        order::resolve_references(&[key("2"), key("1"), key("3"), key("0"), key("x")], &source);
    let expressions: Vec<_> = resolved.iter().map(|key| key.expression.as_str()).collect();
    assert_eq!(expressions, ["lower(i.note)", "i.id", "3", "0", "x"]);
    // Without a select list (wildcards, set operations) a position stays unresolved.
    let wildcard = SqlInsertSourceShape::default();
    assert_eq!(
        order::resolve_references(&[key("1")], &wildcard)[0].expression,
        "1"
    );
    // Constants are dropped; columns, calls and unparsable text are kept.
    let kept = order::without_constants(
        &[
            key("$1"),
            key("'x'"),
            key("id"),
            key("now()"),
            key("lower("),
        ],
        &SqlInsertSourceShape::default(),
    );
    assert_eq!(kept.len(), 3);
}

fn shape(sql: &str, binds: &[(u32, u32)]) -> SqlInsertSourceShape {
    no_mistakes_postgres_sql::analyze_conflict_inserts_with_binds(sql, binds)
        .unwrap()
        .remove(0)
        .source
}

fn resolved(source: &SqlInsertSourceShape, expression: &str) -> String {
    order::resolve_references(&[key(expression)], source)[0]
        .expression
        .clone()
}

#[test]
fn bare_names_resolve_only_when_one_relation_can_supply_them() {
    let tail = "ON CONFLICT (a) DO NOTHING";
    let single = shape(
        &format!("INSERT INTO t (a) SELECT i.a FROM unnest($1::int[]) AS i(a) {tail}"),
        &[],
    );
    assert_eq!(resolved(&single, "a"), "i.a");
    assert_eq!(resolved(&single, "A"), "i.a");
    // Expressions qualify only unambiguous columns present in the select list.
    assert_eq!(resolved(&single, "lower(a)"), "lower(i.a)");
    assert_eq!(resolved(&single, "lower(b)"), "lower(b)");
    assert_eq!(resolved(&single, "b"), "b");
    let wildcard = shape(
        &format!("INSERT INTO t (a) SELECT * FROM u AS i {tail}"),
        &[],
    );
    assert_eq!(resolved(&wildcard, "a"), "a");

    let joined = |from: &str| {
        shape(
            &format!("INSERT INTO t (a) SELECT x.a FROM {from} {tail}"),
            &[],
        )
    };
    let declared = "unnest($1::int[]) AS x(a) CROSS JOIN unnest($2::int[]) AS y(b)";
    assert_eq!(resolved(&joined(declared), "a"), "x.a");
    // Declared by neither relation, by both, or hidden in a plain table: unresolved.
    assert_eq!(resolved(&joined(declared), "c"), "c");
    let both = "unnest($1::int[]) AS x(a) CROSS JOIN unnest($2::int[]) AS y(a)";
    assert_eq!(resolved(&joined(both), "a"), "a");
    let plain = "unnest($1::int[]) AS x(a) CROSS JOIN other AS y";
    assert_eq!(resolved(&joined(plain), "a"), "a");
    let nested = "(unnest($1::int[]) AS x(a) CROSS JOIN other)";
    assert_eq!(resolved(&joined(nested), "a"), "a");
    let unaliased = shape(
        &format!("INSERT INTO t (a) SELECT a FROM unnest($1::int[]) {tail}"),
        &[],
    );
    assert_eq!(resolved(&unaliased, "a"), "a");
}

#[test]
fn recovered_placeholders_are_constant_projections_but_user_spelling_is_not() {
    let sql = "INSERT INTO t (a, b) SELECT sql_placeholder_1::uuid, i.b FROM unnest($1::int[]) AS i(b) ON CONFLICT (a, b) DO NOTHING";
    let count = |source: &SqlInsertSourceShape| source.constant_projections.len();
    assert_eq!(count(&shape(sql, &[(1, 29)])), 1);
    assert_eq!(count(&shape(sql, &[])), 0);
    // A user identifier sharing text with a real placeholder cannot be told apart: fail closed.
    let clash = "INSERT INTO t (a, b) SELECT sql_placeholder_1, sql_placeholder_1 FROM u ON CONFLICT (a, b) DO NOTHING";
    assert_eq!(count(&shape(clash, &[(1, 29)])), 0);
    let values = "INSERT INTO t (a) VALUES (1), (2) ON CONFLICT (a) DO NOTHING";
    assert!(shape(values, &[]).constant_projections.is_empty());
    assert!(shape(values, &[]).relations.is_none());
}

#[test]
fn abstains_on_skipped_tables_while_keeping_unresolved_arbiter_for_catalogued_tables() {
    let lag_facts = no_mistakes_postgres_sql::extract_migration_facts(
        "CREATE TABLE accounts (id integer PRIMARY KEY); CREATE TABLE invoices (id integer PRIMARY KEY);",
    );
    let lag_state =
        no_mistakes_postgres_sql::SchemaState::from_named_files(&[("01.sql", &lag_facts)]);
    let cat_json = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "accounts": {
                "relationKind": "table",
                "primaryKey": { "name": "accounts_pkey", "columns": ["id"] },
                "columns": {
                    "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1 }
                },
                "indexes": {
                    "accounts_pkey": {
                        "keys": [{ "expression": "id", "column": "id" }],
                        "unique": true,
                        "primary": true,
                        "constraintBacked": true,
                        "accessMethod": "btree",
                        "valid": true,
                        "ready": true,
                        "live": true
                    }
                }
            }
        }
    });
    let sup = no_mistakes_postgres_engine::catalog::supplement::supplement_from_value(
        &lag_state,
        Some("public"),
        cat_json,
    )
    .unwrap();
    let catalog = sup.project_observed().unwrap().unwrap();
    assert!(catalog.has_skipped_table("invoices"));

    let skipped_sql = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT (id) DO NOTHING";
    assert!(findings_for_sql("query.ts", 1, skipped_sql, &catalog, true).is_empty());

    let commented_cols = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON /* c */ CONFLICT /* /* nested */ comment */ (id) DO NOTHING";
    assert!(findings_for_sql("query.ts", 1, commented_cols, &catalog, true).is_empty());

    let commented_constraint = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT -- line comment\n ON /* c */ CONSTRAINT invoices_pkey DO NOTHING";
    assert!(findings_for_sql("query.ts", 1, commented_constraint, &catalog, true).is_empty());

    let targetless_sql = "INSERT INTO invoices (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT DO NOTHING";
    let targetless = findings_for_sql("query.ts", 1, targetless_sql, &catalog, true);
    assert_eq!(targetless.len(), 1);
    assert_eq!(targetless[0].target.as_deref(), Some("targetless-arbiter"));

    let bad_sql = "INSERT INTO accounts (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT (missing_col) DO NOTHING";
    let findings = findings_for_sql("query.ts", 2, bad_sql, &catalog, true);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unresolved-arbiter"));

    let commented_valid = "INSERT INTO accounts (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON /* upsert */ CONFLICT (id /* primary key, not external ID ) */) DO NOTHING";
    let commented_findings = findings_for_sql("query.ts", 3, commented_valid, &catalog, true);
    assert!(commented_findings.is_empty(), "{commented_findings:?}");

    let line_commented_valid = "INSERT INTO accounts (id) SELECT input.id FROM unnest($1::integer[]) AS input(id) ORDER BY input.id ON CONFLICT (id -- comment, with ) parens\n) DO NOTHING";
    let line_findings = findings_for_sql("query.ts", 4, line_commented_valid, &catalog, true);
    assert!(line_findings.is_empty(), "{line_findings:?}");
}

#[test]
fn unnest_star_expands_safely_and_routes_unexpandable_wildcards_through_unanalyzable() {
    let schema = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "tables": {
            "shipment_parts": {
                "indexes": {
                    "shipment_parts_key": {
                        "accessMethod": "btree",
                        "unique": true,
                        "primary": false,
                        "constraintBacked": false,
                        "valid": true,
                        "ready": true,
                        "keys": [
                            { "expression": "shipment_id", "descending": false, "nullsFirst": false },
                            { "expression": "revision", "descending": false, "nullsFirst": false },
                            { "expression": "part_id", "descending": false, "nullsFirst": false }
                        ],
                        "includedColumns": [],
                        "predicate": null
                    }
                }
            }
        }
    });
    let catalog = SchemaCatalog::from_json(&schema.to_string()).unwrap();

    let ok = "INSERT INTO shipment_parts (shipment_id, revision, part_id, state) \
              SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[], $4::text[]) \
              ORDER BY 1, 2, 3 ON CONFLICT (shipment_id, revision, part_id) DO NOTHING";
    assert!(findings_for_sql("q.ts", 1, ok, &catalog, true).is_empty());

    let partial_default = "INSERT INTO shipment_parts (shipment_id, revision, part_id) \
                           SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[]) AS s(shipment_id, revision) \
                           ORDER BY s.shipment_id, s.revision, s.unnest \
                           ON CONFLICT (shipment_id, revision, part_id) DO NOTHING";
    assert!(findings_for_sql("q.ts", 1, partial_default, &catalog, true).is_empty());

    let partial_bare_default = "INSERT INTO shipment_parts (shipment_id, revision, part_id) \
                                SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[]) AS s(shipment_id, revision) \
                                ORDER BY shipment_id, revision, unnest \
                                ON CONFLICT (shipment_id, revision, part_id) DO NOTHING";
    assert!(findings_for_sql("q.ts", 1, partial_bare_default, &catalog, true).is_empty());

    let single_schema = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "tables": {
            "items": {
                "indexes": {
                    "items_pkey": {
                        "accessMethod": "btree",
                        "unique": true,
                        "primary": true,
                        "constraintBacked": true,
                        "valid": true,
                        "ready": true,
                        "keys": [{ "expression": "id", "descending": false, "nullsFirst": false }],
                        "includedColumns": [],
                        "predicate": null
                    }
                }
            }
        }
    });
    let single_cat = SchemaCatalog::from_json(&single_schema.to_string()).unwrap();
    for order_by in ["1", "unnest", "unnest.unnest"] {
        let sql = format!(
            "INSERT INTO items (id) SELECT * FROM unnest($1::uuid[]) ORDER BY {order_by} ON CONFLICT (id) DO NOTHING"
        );
        assert!(
            findings_for_sql("q.ts", 1, &sql, &single_cat, true).is_empty(),
            "{order_by}"
        );
    }

    let wrong = "INSERT INTO shipment_parts (shipment_id, revision, part_id, state) \
                 SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[], $4::text[]) \
                 ORDER BY 2, 1, 3 ON CONFLICT (shipment_id, revision, part_id) DO NOTHING";
    let wrong_findings = findings_for_sql("q.ts", 2, wrong, &catalog, false);
    assert_eq!(wrong_findings.len(), 1);
    assert_eq!(
        wrong_findings[0].target.as_deref(),
        Some("noncanonical-order")
    );
    assert!(wrong_findings[0]
        .message
        .contains("1 ASC NULLS LAST, 2 ASC NULLS LAST, 3 ASC NULLS LAST"));

    let missing = "INSERT INTO shipment_parts (shipment_id, revision, part_id, state) \
                   SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[], $4::text[]) \
                   ON CONFLICT (shipment_id, revision, part_id) DO NOTHING";
    let missing_findings = findings_for_sql("q.ts", 3, missing, &catalog, false);
    assert_eq!(missing_findings.len(), 1);
    assert_eq!(
        missing_findings[0].target.as_deref(),
        Some("missing-canonical-order")
    );

    let mismatch = "INSERT INTO shipment_parts (shipment_id, revision, part_id, state) \
                    SELECT * FROM unnest($1::uuid[], $2::integer[], $3::uuid[]) \
                    ORDER BY 1, 2, 3 ON CONFLICT (shipment_id, revision, part_id) DO NOTHING";
    let mismatch_findings = findings_for_sql("q.ts", 4, mismatch, &catalog, false);
    assert_eq!(mismatch_findings.len(), 1);
    assert_eq!(
        mismatch_findings[0].target.as_deref(),
        Some("unresolved-source-order")
    );

    let unknown_table = "INSERT INTO shipment_parts (shipment_id, revision, part_id, state) \
                         SELECT * FROM pending_parts ORDER BY 1, 2, 3 \
                         ON CONFLICT (shipment_id, revision, part_id) DO NOTHING";
    let failed = findings_for_sql("q.ts", 5, unknown_table, &catalog, true);
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].target.as_deref(), Some("unanalyzable-sql"));
    assert!(findings_for_sql("q.ts", 5, unknown_table, &catalog, false).is_empty());
}
