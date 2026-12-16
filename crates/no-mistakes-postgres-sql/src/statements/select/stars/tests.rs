use crate::statements::extract_sql_statement_facts;

fn stars(sql: &str) -> Vec<(String, bool, Option<String>, usize)> {
    extract_sql_statement_facts(sql)
        .selects
        .into_iter()
        .flat_map(|select| select.star_projections)
        .map(|star| {
            (
                star.relation,
                star.qualified,
                star.within_function,
                star.line,
            )
        })
        .collect()
}

fn returning(sql: &str) -> Vec<(String, bool, Option<String>)> {
    extract_sql_statement_facts(sql)
        .returning_stars
        .into_iter()
        .map(|star| (star.relation, star.qualified, star.within_function))
        .collect()
}

#[test]
fn bare_star_records_each_base_relation() {
    assert_eq!(
        stars("SELECT * FROM orders WHERE id = $1"),
        vec![("orders".to_string(), false, None, 1)]
    );
    assert_eq!(
        stars("SELECT * FROM orders o JOIN accounts a ON a.id = o.account_id"),
        vec![
            ("orders".to_string(), false, None, 1),
            ("accounts".to_string(), false, None, 1),
        ]
    );
}

#[test]
fn qualified_star_uses_the_alias_relation() {
    assert_eq!(
        stars("SELECT o.*, a.name FROM orders o JOIN accounts a ON a.id = o.account_id"),
        vec![("orders".to_string(), true, None, 1)]
    );
}

#[test]
fn schema_qualified_name_keeps_the_table() {
    assert_eq!(
        stars("SELECT * FROM public.orders"),
        vec![("public.orders".to_string(), false, None, 1)]
    );
}

#[test]
fn exists_count_and_whole_row_functions_are_distinguished() {
    assert!(stars("SELECT EXISTS (SELECT * FROM orders WHERE account_id = $1)").is_empty());
    assert!(stars("SELECT NOT EXISTS (SELECT * FROM orders WHERE account_id = $1)").is_empty());
    assert!(stars("SELECT COUNT(*) FROM orders").is_empty());
    assert_eq!(
        stars("SELECT row_to_json(o.*) FROM orders o WHERE id = $1"),
        vec![(
            "orders".to_string(),
            true,
            Some("row_to_json".to_string()),
            1
        )]
    );
    assert_eq!(
        stars("SELECT ROW_TO_JSON(o.*) FROM orders o"),
        vec![(
            "orders".to_string(),
            true,
            Some("row_to_json".to_string()),
            1
        )]
    );
}

#[test]
fn cte_and_derived_stars_depend_on_the_consuming_projection() {
    assert!(
        stars("WITH recent AS (SELECT * FROM orders WHERE id > $1) SELECT id FROM recent")
            .is_empty()
    );
    assert_eq!(
        stars("WITH recent AS (SELECT * FROM orders) SELECT recent.* FROM recent"),
        vec![("orders".to_string(), false, None, 1)]
    );
    assert!(stars("WITH r AS (SELECT id, status FROM orders) SELECT * FROM r").is_empty());
    assert!(stars("WITH recent AS (SELECT id FROM orders) SELECT t.* FROM recent t").is_empty());
    assert_eq!(
        stars("SELECT * FROM (SELECT * FROM orders) s"),
        vec![("orders".to_string(), false, None, 1)]
    );
}

#[test]
fn cte_stars_follow_union_width_and_natural_join_operands() {
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-explicit-columns/fixture/cte-chain-scope/review/boundaries.ts"
    ));
    let counts: Vec<_> = fixture
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|sql| stars(sql).len())
        .collect();
    assert_eq!(counts, [1, 1, 1, 0, 1, 1, 0]);
}

#[test]
fn returning_stars_follow_the_target_table() {
    assert_eq!(
        returning("UPDATE orders SET status = 'paid' WHERE id = $1 RETURNING *"),
        vec![("orders".to_string(), false, None)]
    );
    assert_eq!(
        returning("UPDATE orders o SET status = 'paid' WHERE id = $1 RETURNING o.*"),
        vec![("orders".to_string(), true, None)]
    );
    assert_eq!(
        returning("INSERT INTO orders (id) VALUES (1) RETURNING *"),
        vec![("orders".to_string(), false, None)]
    );
    assert!(returning("UPDATE orders SET status = 'paid' WHERE id = $1 RETURNING id").is_empty());
    assert_eq!(
        returning("UPDATE orders o SET status = 'paid' RETURNING row_to_json(o.*)"),
        vec![("orders".to_string(), true, Some("row_to_json".to_string()))]
    );
}

#[test]
fn alias_does_not_hide_whole_row_use_inside_its_own_body() {
    let found = stars(
        "SELECT 1 FROM (SELECT * FROM users) x, \
         LATERAL (SELECT 1 FROM (SELECT x.* FROM posts p) x) l",
    );
    assert!(found.contains(&("users".to_string(), false, None, 1)));
    let later_sibling = stars(
        "SELECT 1 FROM (SELECT * FROM users) x, \
         LATERAL (SELECT 1 FROM (SELECT x.* FROM posts p) y, orders x) l",
    );
    assert!(later_sibling.contains(&("users".to_string(), false, None, 1)));
}

#[test]
fn aliased_join_group_hides_its_components_only_inside_the_group() {
    let found = stars(
        "SELECT u.id, l.j FROM (SELECT * FROM users) u CROSS JOIN LATERAL ( \
         SELECT z.j FROM (posts u CROSS JOIN orders o) joined_rows \
         CROSS JOIN LATERAL (SELECT row_to_json(u) AS j) z) l",
    );
    assert!(found.contains(&("users".to_string(), false, None, 1)));
}

#[test]
fn non_lateral_derived_body_does_not_see_preceding_aliases() {
    let found = stars(
        "SELECT u.id, l.j FROM (SELECT * FROM users) u CROSS JOIN LATERAL ( \
         SELECT z.j FROM posts u CROSS JOIN (SELECT row_to_json(u) AS j) z) l",
    );
    assert!(found.contains(&("users".to_string(), false, None, 1)));
    let lateral = stars(
        "SELECT u.id, l.j FROM (SELECT * FROM users) u CROSS JOIN LATERAL ( \
         SELECT z.j FROM posts u CROSS JOIN LATERAL (SELECT row_to_json(u) AS j) z) l",
    );
    assert!(!lateral.contains(&("users".to_string(), false, None, 1)));
}

#[test]
fn join_condition_does_not_see_later_join_inputs() {
    let found = stars(
        "SELECT u.id FROM (SELECT * FROM users) u CROSS JOIN LATERAL ( \
         SELECT 1 FROM posts p JOIN orders o ON row_to_json(u) IS NOT NULL \
         CROSS JOIN users u) l",
    );
    assert!(found.contains(&("users".to_string(), false, None, 1)));
}

#[test]
fn lateral_body_names_do_not_count_as_uses_of_the_outer_alias() {
    assert!(stars(
        "SELECT posts.id FROM orders CROSS JOIN LATERAL \
         (SELECT posts.* FROM posts WHERE posts.user_id = orders.user_id) posts"
    )
    .is_empty());
    assert!(stars(
        "SELECT u.id FROM orders o JOIN LATERAL \
         (SELECT u.* FROM users u WHERE u.id = o.user_id) u ON TRUE"
    )
    .is_empty());
    assert!(stars(
        "SELECT u.id FROM orders o JOIN LATERAL \
         (SELECT row_to_json(u) FROM users u WHERE u.id = o.user_id) u ON TRUE"
    )
    .is_empty());
    assert_eq!(
        stars(
            "SELECT u.* FROM orders o JOIN LATERAL \
             (SELECT * FROM users u WHERE u.id = o.user_id) u ON TRUE"
        ),
        vec![("users".to_string(), false, None, 1)]
    );
    assert_eq!(
        stars(
            "SELECT u.id FROM orders o JOIN LATERAL \
             (SELECT * FROM users x WHERE row_to_json(u) IS NOT NULL) u ON TRUE"
        ),
        vec![("users".to_string(), false, None, 1)]
    );
}

#[test]
fn quoted_dotted_relation_names_preserve_quotes_in_star_projections() {
    assert_eq!(
        stars("SELECT * FROM \"pg_catalog.pg_class\""),
        vec![("\"pg_catalog.pg_class\"".to_string(), false, None, 1)]
    );
    assert_eq!(
        stars("SELECT \"pg_catalog.pg_class\".* FROM \"pg_catalog.pg_class\""),
        vec![("\"pg_catalog.pg_class\"".to_string(), true, None, 1)]
    );
    assert_eq!(
        returning("UPDATE \"pg_catalog.pg_class\" SET id = 1 RETURNING *"),
        vec![("\"pg_catalog.pg_class\"".to_string(), false, None)]
    );
    assert_eq!(
        stars("SELECT * FROM pg_catalog.pg_class"),
        vec![("pg_catalog.pg_class".to_string(), false, None, 1)]
    );
}

#[test]
fn parenthesized_row_wildcard_records_scope_aliases_and_casts() {
    use crate::statements::{SqlStarColumnAliasedRelation, SqlStarScopeLevel, SqlStarTargetKind};

    let all_stars = |sql: &str| {
        extract_sql_statement_facts(sql)
            .selects
            .into_iter()
            .flat_map(|select| select.star_projections)
            .collect::<Vec<_>>()
    };

    let explicit_col_alias = all_stars("SELECT (w).* FROM widgets AS w(w, label)");
    let star = &explicit_col_alias[0];
    assert_eq!(star.relation, "widgets");
    assert_eq!(
        star.target_kind,
        SqlStarTargetKind::ParenthesizedIdent {
            ident: "w".to_string(),
            scope_levels: vec![SqlStarScopeLevel {
                relations: Vec::new(),
                column_aliased_relations: vec![SqlStarColumnAliasedRelation {
                    relation: "widgets".to_string(),
                    column_aliases: vec!["w".to_string(), "label".to_string()],
                }],
                explicit_columns: Vec::new(),
                has_opaque: false,
            }],
            matched_local_non_base: false,
        }
    );

    let derived_star = all_stars("SELECT (x).* FROM (SELECT * FROM widgets) AS sub");
    assert!(matches!(
        &derived_star
            .iter()
            .find(|s| matches!(s.target_kind, SqlStarTargetKind::ParenthesizedIdent { .. }))
            .unwrap()
            .target_kind,
        SqlStarTargetKind::ParenthesizedIdent {
            scope_levels,
            matched_local_non_base: false,
            ..
        } if scope_levels.len() == 1 && scope_levels[0].has_opaque
    ));

    let derived_cols = all_stars("SELECT (a).* FROM (SELECT 1, 2) AS sub(a, b)");
    assert_eq!(
        derived_cols[0].target_kind,
        SqlStarTargetKind::ParenthesizedIdent {
            ident: "a".to_string(),
            scope_levels: vec![SqlStarScopeLevel {
                relations: Vec::new(),
                column_aliased_relations: Vec::new(),
                explicit_columns: vec!["a".to_string(), "b".to_string()],
                has_opaque: false,
            }],
            matched_local_non_base: false,
        }
    );

    let table_fn = all_stars("SELECT (x).* FROM unnest(ARRAY[1]) AS t(x)");
    assert_eq!(
        table_fn[0].target_kind,
        SqlStarTargetKind::ParenthesizedIdent {
            ident: "x".to_string(),
            scope_levels: vec![SqlStarScopeLevel {
                relations: Vec::new(),
                column_aliased_relations: Vec::new(),
                explicit_columns: vec!["x".to_string()],
                has_opaque: true,
            }],
            matched_local_non_base: false,
        }
    );

    let cte_peer = all_stars("WITH c AS (SELECT 1 AS a) SELECT (a).* FROM widgets JOIN c ON true");
    assert!(matches!(
        &cte_peer[0].target_kind,
        SqlStarTargetKind::ParenthesizedIdent {
            scope_levels,
            matched_local_non_base: false,
            ..
        } if scope_levels.len() == 1
            && scope_levels[0].relations == vec!["widgets".to_string()]
            && scope_levels[0].has_opaque
    ));

    let col_shadows_derived =
        all_stars("SELECT (payload).* FROM envelopes, (SELECT 1 AS a) AS payload");
    assert_eq!(
        col_shadows_derived[0].target_kind,
        SqlStarTargetKind::ParenthesizedIdent {
            ident: "payload".to_string(),
            scope_levels: vec![SqlStarScopeLevel {
                relations: vec!["envelopes".to_string()],
                column_aliased_relations: Vec::new(),
                explicit_columns: vec!["a".to_string()],
                has_opaque: false,
            }],
            matched_local_non_base: true,
        }
    );

    let upd = extract_sql_statement_facts("UPDATE widgets AS w SET id = 1 RETURNING (w).*");
    assert!(matches!(
        &upd.returning_stars[0].target_kind,
        SqlStarTargetKind::ParenthesizedIdent { ident, scope_levels, .. }
        if ident == "w"
            && scope_levels.len() == 1
            && scope_levels[0].relations == vec!["widgets".to_string()]
    ));
    let del = extract_sql_statement_facts("DELETE FROM widgets AS w RETURNING (w).*");
    assert_eq!(del.returning_stars[0].relation, "widgets");

    let cast = all_stars("SELECT (w::widgets).* FROM widgets AS w");
    assert_eq!(cast[0].relation, "widgets");
    assert_eq!(cast[0].target_kind, SqlStarTargetKind::StaticCast);

    let call_star = all_stars("SELECT (make_row()).* FROM widgets");
    assert_eq!(
        call_star[0].target_kind,
        SqlStarTargetKind::UnrecognizedExpr
    );

    let nested_derived = all_stars("SELECT (id).* FROM ((SELECT a.id FROM widgets AS a)) AS x");
    assert!(matches!(
        &nested_derived[0].target_kind,
        SqlStarTargetKind::ParenthesizedIdent { scope_levels, .. }
        if scope_levels.len() == 1
            && scope_levels[0].explicit_columns == vec!["id".to_string()]
    ));

    let values_derived = all_stars("SELECT (x).* FROM (VALUES (1)) AS x");
    assert!(matches!(
        &values_derived[0].target_kind,
        SqlStarTargetKind::ParenthesizedIdent {
            scope_levels,
            ..
        } if scope_levels.len() == 1 && scope_levels[0].has_opaque
    ));
}

#[test]
fn derived_output_columns_covers_nested_compound_and_values() {
    use sqlparser::{
        ast::{Query, SetExpr, Statement},
        dialect::PostgreSqlDialect,
        parser::Parser,
    };

    let parse_query = |sql: &str| match Parser::parse_sql(&PostgreSqlDialect {}, sql)
        .unwrap()
        .pop()
        .unwrap()
    {
        Statement::Query(q) => q,
        other => panic!("expected query, got {other:?}"),
    };

    let base = parse_query("SELECT id, t.label, 1 AS k FROM widgets AS t");
    assert_eq!(
        crate::star_projection::derived_output_columns(&base),
        Some(vec!["id".to_string(), "label".to_string(), "k".to_string()])
    );
    let partial_alias = parse_query("SELECT id, payload FROM envelopes");
    assert_eq!(
        crate::star_projection::overlay_derived_columns(
            &partial_alias,
            &["renamed_id".to_string()]
        ),
        Some(vec!["renamed_id".to_string(), "payload".to_string()])
    );
    let unnamed_call = parse_query("SELECT make_row()");
    assert_eq!(
        crate::star_projection::derived_output_columns(&unnamed_call),
        None
    );

    let wrapped = Query {
        body: Box::new(SetExpr::Query(base)),
        ..*parse_query("SELECT 1")
    };
    assert_eq!(
        crate::star_projection::derived_output_columns(&wrapped),
        Some(vec!["id".to_string(), "label".to_string(), "k".to_string()])
    );

    let wildcard = parse_query("SELECT * FROM widgets");
    assert_eq!(
        crate::star_projection::derived_output_columns(&wildcard),
        None
    );

    let values = parse_query("VALUES (1)");
    assert_eq!(
        crate::star_projection::derived_output_columns(&values),
        None
    );
    assert_eq!(
        crate::star_projection::overlay_derived_columns(
            &parse_query("VALUES (1, 2)"),
            &["left".to_string(), "right".to_string()]
        ),
        Some(vec!["left".to_string(), "right".to_string()])
    );
    assert_eq!(
        crate::star_projection::overlay_derived_columns(
            &parse_query("VALUES (1, 2)"),
            &["left".to_string()]
        ),
        None
    );
    assert_eq!(
        crate::star_projection::overlay_derived_columns(
            &parse_query("VALUES (1), (2, 3)"),
            &["left".to_string(), "right".to_string()]
        ),
        None
    );
    assert_eq!(
        crate::star_projection::overlay_derived_columns(
            &parse_query("VALUES (1)"),
            &["left".to_string(), "extra".to_string()]
        ),
        None
    );
    assert_eq!(
        crate::star_projection::derived_output_columns(&parse_query("SELECT 1")),
        Some(vec!["?column?".to_string()])
    );
}

#[test]
fn full_location_demand_tracks_parenthesized_cast_unrecognized_and_returning_stars() {
    let sql = "SELECT *,\n  (w).*,\n  (w::widgets).*,\n  (make_row()).*\nFROM widgets AS w;\nUPDATE widgets AS w SET label = 'ok'\nFROM envelopes AS e\nRETURNING *,\n  e.*,\n  (w).*,\n  (NULL::envelopes).*,\n  (make_row()).*;";
    let facts = crate::statements::extract_sql_statement_facts_with_location_demand(
        sql,
        false,
        &[],
        crate::statement_facts::SqlLocationDemand::Full,
    );
    assert!(facts.variant_locations.is_some());
    assert_eq!(facts.selects[0].star_projections.len(), 4);
    assert_eq!(facts.returning_stars.len(), 5);
}
