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
