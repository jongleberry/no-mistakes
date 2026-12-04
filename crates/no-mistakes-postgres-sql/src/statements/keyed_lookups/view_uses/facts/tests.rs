use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

#[test]
fn merged_keys_keep_one_ownership_proof_and_conditional_dependencies() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/merged-catalog-key-dependencies.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut view_uses = Vec::new();
    for statement in &statements {
        super::collect(statement, &mut view_uses);
    }
    let mut views = view_uses
        .iter()
        .filter(|view| view.relation == "view_people");
    let deduplicated = views.next().unwrap();
    assert_eq!(deduplicated.column_keys.len(), 1);
    let conditional = views.next().unwrap();
    assert!(!conditional.proven_id);
    assert!(!conditional.qualified_peer_keys.is_empty());
    let null_extended = views.next().unwrap();
    assert!(!null_extended.proven_id);
}

#[test]
fn lookup_proofs_use_the_window_owner_and_the_retained_natural_right_column() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/review-window-and-right-join-scope.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut view_uses = Vec::new();
    for statement in &statements {
        super::collect(statement, &mut view_uses);
    }
    let [wrapped, cte, right, full, opaque, sort, natural_opaque] = view_uses.as_slice() else {
        panic!("expected seven saved view uses");
    };
    assert!(!wrapped.proven_id);
    assert!(cte.proven_id);
    assert!(!right.proven_id);
    assert!(!full.proven_id);
    assert!(!opaque.proven_id);
    assert!(!sort.proven_id);
    assert!(!natural_opaque.proven_id);
}

#[test]
fn review_round_2_bindings_isolate_nested_joins_ctes_and_natural_full_joins() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/review-round-2.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut view_uses = Vec::new();
    for statement in &statements {
        super::collect(statement, &mut view_uses);
    }
    let at_line = |line: usize| {
        view_uses
            .iter()
            .filter(|usage| usage.line == line)
            .collect::<Vec<_>>()
    };
    let q1_dep = at_line(3);
    assert_eq!(q1_dep.len(), 1);
    assert!(!q1_dep[0].proven_id);

    let q1_indep = at_line(10);
    assert_eq!(q1_indep.len(), 1);
    assert!(q1_indep[0].proven_id || !q1_indep[0].column_keys.is_empty());

    let q2_schema = at_line(18);
    assert_eq!(q2_schema.len(), 1);
    assert!(!q2_schema[0].proven_id);

    let q7_limit = at_line(47);
    assert!(!q7_limit[0].proven_id);

    let q7_unlimited = at_line(54);
    assert!(q7_unlimited[0].proven_id);

    let q8_wildcard_indep = at_line(63);
    assert!(q8_wildcard_indep[0].proven_id);

    let q8_wildcard_dep = at_line(70);
    assert!(!q8_wildcard_dep[0].proven_id);
}

#[test]
fn lateral_group_results_require_keys_independent_of_grouping() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/lateral-grouped-row-results.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let keys: Vec<_> = statements
        .iter()
        .map(|statement| {
            let mut views = Vec::new();
            super::collect(statement, &mut views);
            views
                .iter()
                .find(|view| view.relation == "view_people")
                .unwrap()
                .proven_id
        })
        .collect();
    assert_eq!(keys, [false, true, false, false, true]);
}

#[test]
fn lateral_grouping_labels_preserve_input_precedence_and_row_dependencies() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/lateral-grouping-column-scope.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut views = Vec::new();
    for statement in &statements {
        super::collect(statement, &mut views);
    }
    let keys: Vec<_> = views.iter().map(|view| view.proven_id).collect();
    assert_eq!(keys, [false, false, true, false, true]);
}

#[test]
fn lateral_distinct_and_wildcard_dependencies_follow_the_root_select() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/lateral-distinct-and-wildcard-scope.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut views = Vec::new();
    for statement in &statements {
        super::collect(statement, &mut views);
    }
    let keys: Vec<_> = views.iter().map(|view| view.proven_id).collect();
    assert_eq!(keys, [false, false, true, false, false, true]);
}

#[test]
fn merge_nested_embeddings_use_only_their_action_keys() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/merge-nested-actions.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let proofs: Vec<Vec<_>> = statements
        .iter()
        .map(|statement| {
            let mut views = Vec::new();
            super::collect(statement, &mut views);
            views.into_iter().map(|view| view.whole_row_on_id).collect()
        })
        .collect();
    assert_eq!(
        proofs,
        [
            vec![true],
            vec![false],
            vec![false],
            vec![true],
            vec![true, true],
            vec![false],
        ]
    );
}
