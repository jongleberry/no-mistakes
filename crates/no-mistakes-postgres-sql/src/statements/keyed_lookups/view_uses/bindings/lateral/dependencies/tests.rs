use super::super::super::collect_bindings;
use super::LateralDependencies;
use crate::fx::FxHashSet;
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn natural_join_lookup_keeps_catalog_and_opaque_match_guards() {
    use crate::statement_facts::SqlViewKeyCondition;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/natural-catalog-output-dependencies.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let conditions: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let mut candidates = Vec::new();
            let scope = collect_bindings(
                query.body.as_select().unwrap(),
                false,
                &(),
                &[],
                &mut candidates,
                &mut FxHashSet::default(),
            );
            let view = candidates
                .iter()
                .position(|candidate| candidate.relation == "view_people")
                .unwrap();
            scope.lateral_outputs["d"]
                .for_column(Some("lookup"))
                .filter(|dependency| dependency.index == view)
                .map(|dependency| dependency.conditions)
                .collect::<Vec<_>>()
        })
        .collect();
    for case in &conditions[..2] {
        assert!(
            case.iter()
                .any(|conjunction| conjunction.contains(&SqlViewKeyCondition::Unknown)),
            "{conditions:?}"
        );
    }
    for case in &conditions[2..] {
        assert!(
            case.iter()
                .any(|conjunction| conjunction.iter().any(|guard| matches!(
                    guard,
                    SqlViewKeyCondition::Column { peer, column, present: false }
                        if peer.relation == "notes" && column == "k"
                ))),
            "{conditions:?}"
        );
    }
    for case in &conditions[1..3] {
        assert!(
            case.iter().any(Vec::is_empty),
            "NATURAL FULL JOIN lookup still reads the view's k: {conditions:?}"
        );
    }
    assert!(
        conditions[3]
            .iter()
            .all(|conjunction| !conjunction.is_empty()),
        "NATURAL LEFT JOIN lookup is independent when notes owns k: {conditions:?}"
    );
}

#[test]
fn natural_left_null_extension_tracks_opaque_match_columns() {
    use crate::statement_facts::SqlViewKeyCondition;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/opaque-natural-left-match.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut guards = statements.iter().map(|statement| {
        let Statement::Query(query) = statement else {
            panic!("expected a saved SELECT");
        };
        let mut candidates = Vec::new();
        let scope = collect_bindings(
            query.body.as_select().unwrap(),
            false,
            &(),
            &[],
            &mut candidates,
            &mut FxHashSet::default(),
        );
        assert_eq!(candidates[0].relation, "view_people");
        scope.lateral_outputs["d"]
            .independence("lookup", 0)
            .unwrap()
    });
    let catalog_only = guards.next().unwrap();
    let opaque = guards.next().unwrap();
    assert!(catalog_only.iter().any(|conjunction| matches!(
        conjunction.as_slice(),
        [SqlViewKeyCondition::Column { peer, column, present: true }]
            if peer.relation == "notes" && column == "k"
    )));
    let unknown = vec![SqlViewKeyCondition::Unknown];
    assert!(!catalog_only.contains(&unknown));
    assert!(opaque.contains(&unknown), "{opaque:?}");
}

#[test]
fn using_match_tracks_nested_null_extension_of_the_key() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/nested-using-null-matches.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let proofs: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let mut candidates = Vec::new();
            let scope = collect_bindings(
                query.body.as_select().unwrap(),
                false,
                &(),
                &[],
                &mut candidates,
                &mut FxHashSet::default(),
            );
            assert_eq!(candidates[0].relation, "view_people");
            scope.lateral_outputs["d"].independence("lookup", 0)
        })
        .collect();
    assert!(matches!(proofs.as_slice(), [None, Some(_)]), "{proofs:?}");
}

#[test]
fn joined_outputs_keep_filters_from_alias_free_lateral_inputs() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/alias-free-lateral.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let proofs: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let mut candidates = Vec::new();
            let scope = collect_bindings(
                query.body.as_select().unwrap(),
                false,
                &(),
                &[],
                &mut candidates,
                &mut FxHashSet::default(),
            );
            assert_eq!(candidates[0].relation, "view_people");
            LateralDependencies::independence(&scope.lateral_outputs["j"], "id", 0)
        })
        .collect();
    assert_eq!(proofs, [None, Some(Vec::new())]);
}

#[test]
fn catalog_only_merge_keeps_other_join_input_candidates() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/catalog-only-joined-columns.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected one saved SELECT");
    };
    let mut candidates = Vec::new();
    let scope = collect_bindings(
        query.body.as_select().unwrap(),
        true,
        &(),
        &[],
        &mut candidates,
        &mut FxHashSet::default(),
    );
    let output = &scope.join_outputs["j"];
    assert!(super::super::super::catalog_only(
        &output.merged_using["id"]
    ));
    assert!(output
        .column_dependencies(Some("id"))
        .any(|dependency| candidates[dependency.index].relation == "view_ids"));
}

#[test]
fn named_natural_output_retains_catalog_presence_in_lateral_key() {
    use crate::statement_facts::SqlViewKeyCondition;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/conditional-natural-lateral.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected one saved SELECT");
    };
    let mut candidates = Vec::new();
    let scope = collect_bindings(
        query.body.as_select().unwrap(),
        false,
        &(),
        &[],
        &mut candidates,
        &mut FxHashSet::default(),
    );
    assert_eq!(candidates[0].relation, "view_ids");
    let alternatives = scope.lateral_outputs["d"].independence("id", 0).unwrap();
    assert!(matches!(
        alternatives.as_slice(),
        [conditions] if matches!(conditions.as_slice(), [SqlViewKeyCondition::Column {
            peer, column, present: true
        }] if peer.relation == "view_ids" && column == "k")
    ));
}

#[test]
fn unattributed_lateral_column_guards_other_columns_dependencies_with_physical_absence() {
    use crate::statement_facts::SqlViewKeyCondition;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/conditional-lateral-column-guard.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected one saved SELECT");
    };
    let mut candidates = Vec::new();
    let scope = collect_bindings(
        query.body.as_select().unwrap(),
        false,
        &(),
        &[],
        &mut candidates,
        &mut FxHashSet::default(),
    );
    let output = &scope.lateral_outputs["d"];
    assert_eq!(output.independence("k", 0), None);
    let id_deps = output.independence("id", 0).unwrap();
    assert!(matches!(
        id_deps.as_slice(),
        [conditions] if matches!(conditions.as_slice(), [SqlViewKeyCondition::Column {
            peer, column, present: false
        }] if peer.relation == "unknown_peer" && column == "id")
    ));
}

#[test]
fn lateral_layouts_follow_preceding_bindings_and_natural_left_column_owners() {
    use crate::statement_facts::SqlViewKeyCondition;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/review-round-2.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut outputs = statements.iter().rev().take(3).map(|statement| {
        let Statement::Query(query) = statement else {
            panic!("expected a saved SELECT");
        };
        let mut candidates = Vec::new();
        let scope = collect_bindings(
            query.body.as_select().unwrap(),
            false,
            &(),
            &[],
            &mut candidates,
            &mut FxHashSet::default(),
        );
        (scope, candidates)
    });
    let (natural, candidates) = outputs.next().unwrap();
    let view = candidates
        .iter()
        .position(|row| row.relation == "view_people")
        .unwrap();
    let conditions = natural.lateral_outputs["d"]
        .independence("lookup", view)
        .unwrap();
    assert!(conditions
        .iter()
        .any(|alternative| alternative.iter().any(|condition| matches!(
            condition,
            SqlViewKeyCondition::Column { peer, column, present: false }
                if peer.relation == "no_alias_columns" && column == "k"
        ))));
    let (opaque, _) = outputs.next().unwrap();
    assert!(!opaque.derived_columns.contains_key("d"));
    let (known, _) = outputs.next().unwrap();
    assert_eq!(known.derived_columns["d"], ["score"]);
}

#[test]
fn named_lateral_arguments_preserve_value_dependencies() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/named-lateral-arguments.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let proofs: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let mut candidates = Vec::new();
            collect_bindings(
                query.body.as_select().unwrap(),
                false,
                &(),
                &[],
                &mut candidates,
                &mut FxHashSet::default(),
            );
            let [view] = candidates.as_slice() else {
                panic!("expected one physical view input");
            };
            view.key_proof == super::super::super::key::KeyProof::Qualified
        })
        .collect();
    assert_eq!(proofs, [true, false, true, false]);
}
