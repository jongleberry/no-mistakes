use super::fixture_facts;
mod review_round_2;

#[test]
fn explicit_function_columns_supply_lateral_key_dependencies() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/table-function-key-ownership.sql"
    ));
    let facts = super::extract_sql_statement_facts_with_policy(
        sql,
        false,
        None,
        super::SqlLocationDemand::None,
        super::StatementPolicySources {
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    let [dependent, independent] = facts.view_uses.as_slice() else {
        panic!("expected two saved view uses");
    };
    assert!(!dependent.proven_id);
    assert!(dependent.column_keys.is_empty());
    assert!(dependent.qualified_peer_keys.is_empty());
    assert!(independent.proven_id);
    assert!(independent.column_keys.is_empty());
    assert!(independent.qualified_peer_keys.is_empty());
}

#[test]
fn reports_only_reachable_row_lookups_and_distinct_frame_outputs() {
    let facts = fixture_facts("review-row-guards");
    let sites: Vec<_> = facts
        .duplicate_keyed_lookups
        .iter()
        .map(|fact| (fact.first_line, fact.line))
        .collect();

    assert_eq!(
        sites,
        [
            (12, 13),
            (20, 21),
            (27, 28),
            (32, 33),
            (48, 49),
            (54, 55),
            (60, 61),
            (66, 67),
            (86, 87),
            (97, 96),
            (108, 109),
            (120, 121),
            (131, 132),
            (142, 143),
            (148, 149),
            (169, 170),
            (175, 176),
            (184, 185),
            (200, 201),
            (206, 207),
            (212, 213),
            (218, 219),
            (224, 225),
            (230, 231),
            (241, 242),
        ]
    );
}

#[test]
fn respects_planner_demand_and_equivalent_set_targets() {
    let facts = fixture_facts("review-planner-guards");
    let sites: Vec<_> = facts
        .duplicate_keyed_lookups
        .iter()
        .map(|fact| (fact.first_line, fact.line))
        .collect();

    assert_eq!(
        sites,
        [
            (15, 16),
            (23, 24),
            (35, 36),
            (41, 42),
            (67, 68),
            (79, 80),
            (101, 104),
            (111, 113),
            (122, 124),
            (139, 140),
            (147, 148),
            (159, 161),
            (166, 167),
            (173, 174),
        ]
    );
}

#[test]
fn respects_output_stages_and_row_demand() {
    let facts = fixture_facts("review-output-stages");
    let sites: Vec<_> = facts
        .duplicate_keyed_lookups
        .iter()
        .map(|fact| (fact.first_line, fact.line))
        .collect();

    assert_eq!(
        sites,
        [
            (7, 8),
            (18, 19),
            (24, 25),
            (40, 41),
            (50, 52),
            (61, 62),
            (66, 67),
            (77, 78),
            (83, 84),
            (92, 93),
            (97, 98),
            (106, 107),
            (111, 112),
        ]
    );
}

#[test]
fn preserves_returning_join_coalesce_cte_and_decimal_limit_guards() {
    let facts = fixture_facts("review-guard-propagation");
    let sites: Vec<_> = facts
        .duplicate_keyed_lookups
        .iter()
        .map(|fact| (fact.first_line, fact.line))
        .collect();

    assert_eq!(
        sites,
        [
            (9, 10),
            (15, 16),
            (21, 22),
            (35, 36),
            (42, 43),
            (54, 55),
            (61, 62),
            (68, 69),
            (75, 76),
            (82, 83),
            (102, 103),
            (112, 113),
            (130, 131),
            (139, 140),
            (178, 179),
            (186, 187),
            (194, 195),
        ]
    );
}

#[test]
fn covers_edge_sql_normalizer_and_clause_paths() {
    use crate::statements::{
        extract_sql_statement_facts_with_policy, SqlLocationDemand, StatementPolicySources,
    };

    let statements = [
        "SELECT EXISTS (SELECT (SELECT a.n FROM accounts a WHERE a.id = o.id) FROM orders o LIMIT 1e-2);",
        "SELECT EXISTS (SELECT (SELECT a.n FROM accounts a WHERE a.id = o.id) FROM orders o LIMIT 0x10);",
        "SELECT EXISTS (SELECT (SELECT a.n FROM accounts a WHERE a.id = o.id) FROM orders o LIMIT 1e999999999999999999999);",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.abs(1, 2) = 1);",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.abs(ALL 1) = 1);",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.abs(x => 1) = 1);",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.lower('a', 'b') = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.lower(ALL 'a') = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.lower(x => 'a') = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.md5(DISTINCT 'a') = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substr('a') = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substr(ALL 'a', 1) = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substr(x => 'a', 1) = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substr('a', x => 1) = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substr('a', 1, x => 2) = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substr('a', 1, 2, 3) = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substring('abc', 'a') = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (pg_catalog.substr('abc', 'a') = 'a');",
        "SELECT (SELECT ARRAY[] FROM accounts a WHERE a.id = o.id) FROM orders o;",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND nullif('a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND nullif(x => 'a', 'b');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND nullif('a', x => 'b');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND pg_catalog.lower(DISTINCT 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND pg_catalog.lower(CAST(missing.col IS NULL AS text));",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (CAST(missing.col IS NULL AS text) = 'a');",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (NOT (missing.col IS NULL));",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND ((missing.col IS NULL) AND true);",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (true AND (missing.col IS NULL));",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND ((missing.col IS NULL) IS DISTINCT FROM true);",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (true IS DISTINCT FROM (missing.col IS NULL));",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND ((missing.col IS NULL) IS TRUE);",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND ((missing.col IS NULL) IN (true, false));",
        "SELECT o.id FROM orders o LEFT JOIN accounts a1 ON a1.id = o.account_id AND (-NULL = 1);",
        "SELECT (SELECT 1 FROM UNNEST(ARRAY[1])) FROM orders o ORDER BY (SELECT 1 FROM UNNEST(ARRAY[1]));",
        "SELECT (SELECT a.id FROM accounts a WHERE a.id = o.id ORDER BY a.id USING <) FROM orders o ORDER BY (SELECT a.id FROM accounts a WHERE a.id = o.id ORDER BY a.id USING <);",
        "SELECT o.id FROM orders o GROUP BY -1;",
        "SELECT
            pg_catalog.replace(ALL 'a', 'b', 'c'),
            pg_catalog.replace('a', 'b'),
            pg_catalog.replace(1, 'b', NULL),
            pg_catalog.replace(o.name, 'b', NULL),
            pg_catalog.lag() OVER (),
            pg_catalog.lag(o.id, 0::bigint) OVER (),
            pg_catalog.sum(o.amount) OVER w2
        FROM orders o
        WINDOW w1 AS (ORDER BY o.id), w2 AS (w1);",
        "SELECT
            (SELECT a.n FROM accounts a WHERE a.id = o.id ORDER BY ALL),
            (SELECT a.n FROM accounts a WHERE a.id = o.id LIMIT ALL),
            (SELECT a.n FROM accounts a WHERE a.id = o.id LIMIT missing.n),
            (SELECT (SELECT 1) FROM accounts a WHERE a.id = o.id)
        FROM orders o;",
        "SELECT pg_catalog.count(o.id) FROM orders o WHERE false GROUP BY ROLLUP (o.id);",
        "SELECT pg_catalog.count(o.id) FROM orders o WHERE false GROUP BY GROUPING SETS (((o.id, o.account_id)), (o.id));",
        "SELECT EXISTS (SELECT (SELECT pg_catalog.count(1) FROM accounts a) FROM orders o);",
        "MERGE INTO orders o USING incoming s ON o.id = s.id AND o.enabled
        WHEN MATCHED AND o.enabled THEN DELETE
        WHEN MATCHED AND o.ready THEN UPDATE SET account_name = '';",
        "SELECT o.id FROM orders o GROUP BY ALL;",
        "SELECT o.id FROM orders o GROUP BY 0, 1.5;",
        "SELECT o.id FROM orders o GROUP BY GROUPING SETS (());",
        "SELECT 1 AS a, 2 AS a GROUP BY a;",
        "SELECT (SELECT a.id FROM accounts a WHERE a.id = o.id AND a.code = 01_000)
        FROM orders o
        ORDER BY (SELECT a.id FROM accounts a WHERE a.id = o.id AND a.code = 1000);",
        "SELECT pg_catalog.sum(ALL o.amount) FROM orders o ORDER BY pg_catalog.sum(o.amount);",
        "SELECT (SELECT b.id FROM accounts b WHERE b.id = a.id) FROM accounts a, accounts a;",
        "SELECT pg_catalog.sum(CASE WHEN o.flag THEN pg_catalog.count(o.id) ELSE 0 END) OVER () FROM orders o;",
    ];
    let mut failures = Vec::new();
    for sql in statements {
        let facts = extract_sql_statement_facts_with_policy(
            sql,
            false,
            None,
            SqlLocationDemand::None,
            StatementPolicySources {
                collect_duplicate_keyed_lookups: true,
                ..Default::default()
            },
            false,
        );
        if facts.parse_failed {
            failures.push(sql);
        } else {
            assert!(
                facts.duplicate_keyed_lookups.is_empty(),
                "unexpected finding for: {sql}"
            );
        }
    }
    assert!(failures.is_empty(), "parse failures: {failures:#?}");
}

#[test]
fn covers_non_catalog_window_frames_and_grouped_join_output_aliases() {
    use crate::statements::{
        extract_sql_statement_facts_with_policy, SqlLocationDemand, StatementPolicySources,
    };

    let window_sql = "SELECT public.row_number() OVER (ROWS BETWEEN \
        (SELECT a.id FROM accounts a WHERE a.id = o.account_id) PRECEDING AND \
        (SELECT b.id FROM accounts b WHERE b.id = o.account_id) FOLLOWING) \
        FROM orders o;";
    let window_facts = extract_sql_statement_facts_with_policy(
        window_sql,
        false,
        None,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_duplicate_keyed_lookups: true,
            ..Default::default()
        },
        false,
    );
    assert!(!window_facts.parse_failed);
    assert_eq!(window_facts.duplicate_keyed_lookups.len(), 1);

    let grouped_join_sql = "SELECT j.payload, 1 AS grp \
        FROM (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p) j \
        GROUP BY grp;";
    let grouped_facts = extract_sql_statement_facts_with_policy(
        grouped_join_sql,
        false,
        None,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    assert!(!grouped_facts.parse_failed);
    assert_eq!(grouped_facts.view_uses.len(), 1);
    assert!(grouped_facts.view_uses[0]
        .unqualified_columns
        .iter()
        .any(|col| col == "grp"));

    let known_group_sql = "SELECT n.grp FROM (VALUES (1)) n(grp) GROUP BY grp;";
    let known_facts = extract_sql_statement_facts_with_policy(
        known_group_sql,
        false,
        None,
        SqlLocationDemand::None,
        StatementPolicySources {
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    assert!(!known_facts.parse_failed);
    assert!(known_facts.view_uses.is_empty());
}

#[test]
fn emits_each_aggregate_stage_lookup_site_once() {
    let facts = fixture_facts("review-aggregate-followups");
    let lines: Vec<_> = facts
        .duplicate_keyed_lookups
        .iter()
        .map(|lookup| lookup.line)
        .collect();
    assert_eq!(lines, [4, 9, 15, 21, 28, 51, 60, 72, 78]);
}

#[test]
fn eager_scan_visits_a_window_and_leaves_its_nested_aggregate_to_window_evaluation() {
    use sqlparser::ast::{Expr, Statement};
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::parser::Parser;

    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-followups/window-eager.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, source).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected a saved SELECT");
    };
    let select = query.body.as_select().unwrap();
    let expr = super::super::select_item_expr(&select.projection[0]).unwrap();
    let mut visited = 0;
    super::super::function_clauses::visit_eager_functions(expr, &mut |input| {
        assert!(matches!(input, Expr::Function(function) if function.over.is_some()));
        visited += 1;
    });
    assert_eq!(visited, 1);
}

#[test]
fn a_preserved_using_column_cannot_prove_a_view_key_against_itself() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/followups.sql"
    ));
    let facts = super::extract_sql_statement_facts_with_policy(
        source,
        false,
        None,
        super::SqlLocationDemand::None,
        super::StatementPolicySources {
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    assert!(!facts.parse_failed);
    let view = facts
        .view_uses
        .iter()
        .find(|usage| usage.line == 147 && usage.relation == "view_people")
        .unwrap();
    assert!(!view.proven_id);
}

#[test]
fn review_round_fixes_preserve_cte_labels_values_isolation_and_natural_cte_joins() {
    let view_sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/review-round-fixes.sql"
    ));
    let view_facts = super::extract_sql_statement_facts_with_policy(
        view_sql,
        false,
        None,
        super::SqlLocationDemand::None,
        super::StatementPolicySources {
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    assert!(!view_facts.parse_failed);
    let proven: Vec<_> = view_facts
        .view_uses
        .iter()
        .filter(|usage| usage.relation == "view_people")
        .map(|usage| {
            (
                usage.line,
                usage.proven_id,
                usage.natural_join_peers.first().cloned(),
            )
        })
        .collect();
    assert_eq!(proven.len(), 22, "{proven:#?}");
    assert!(!proven[0].1 && !proven[1].1 && proven[2].1);
    assert!(!proven[3].1 && !proven[4].1 && !proven[5].1 && !proven[6].1);
    assert!(
        proven[7].1 && !proven[8].1 && proven[9].1 && !proven[10].1,
        "{proven:#?}"
    );
    assert!(!proven[11].1 && !proven[12].1 && !proven[13].1 && !proven[14].1);
    assert_eq!(
        proven[11]
            .2
            .as_ref()
            .map(|p| (&p.known_columns[..], p.opaque)),
        Some((&["display_name".into(), "marker".into()][..], false))
    );
    assert_eq!(
        proven[12]
            .2
            .as_ref()
            .map(|p| (&p.known_columns[..], p.opaque)),
        Some((&["marker".into(), "unrelated".into()][..], false))
    );
    assert_eq!(proven[13].2.as_ref().map(|p| p.opaque), Some(true));
    assert_eq!(
        proven[14]
            .2
            .as_ref()
            .map(|p| (&p.known_columns[..], p.opaque)),
        Some((&["display_name".into(), "marker".into()][..], false))
    );

    let label_sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/review-output-labels.sql"
    ));
    let label_facts = super::extract_sql_statement_facts_with_policy(
        label_sql,
        false,
        None,
        super::SqlLocationDemand::None,
        super::StatementPolicySources {
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    assert!(!label_facts.parse_failed);
    assert!(
        label_facts
            .view_uses
            .iter()
            .any(|usage| usage.line == 7 && !usage.proven_id),
        "{:#?}",
        label_facts.view_uses
    );

    let agg_sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/review-named-args-and-aggregates.sql"
    ));
    let agg_facts = super::extract_sql_statement_facts_with_policy(
        agg_sql,
        false,
        None,
        super::SqlLocationDemand::None,
        super::StatementPolicySources {
            collect_duplicate_keyed_lookups: true,
            collect_view_uses: true,
            ..Default::default()
        },
        false,
    );
    assert!(!agg_facts.parse_failed);
    assert!(agg_facts
        .view_uses
        .iter()
        .any(|usage| usage.line == 20 && usage.proven_id));
    assert!(agg_facts.duplicate_keyed_lookups.is_empty());
}
