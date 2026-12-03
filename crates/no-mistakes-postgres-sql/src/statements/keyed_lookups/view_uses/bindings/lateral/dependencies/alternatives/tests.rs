use super::super::super::super::collect_bindings;
use super::MAX_ALTERNATIVES_PER_CANDIDATE;
use crate::fx::FxHashSet;
use crate::statement_facts::SqlViewKeyCondition;
use sqlparser::{ast::Statement, dialect::PostgreSqlDialect, parser::Parser};

#[test]
fn lateral_projection_alternatives_stay_bounded_per_candidate() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-dependency-work/lateral-projections.sql"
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
    assert_eq!(candidates[0].relation, "view_people");
    assert_eq!(
        scope.lateral_outputs["d5"]
            .for_column(Some("k5"))
            .filter(|dependency| dependency.index == 0)
            .count(),
        MAX_ALTERNATIVES_PER_CANDIDATE
    );
    for (alias, column) in [("d6", "k6"), ("d7", "k7")] {
        let conditions: Vec<_> = scope.lateral_outputs[alias]
            .for_column(Some(column))
            .filter(|dependency| dependency.index == 0)
            .map(|dependency| dependency.conditions)
            .collect();
        assert_eq!(conditions.len(), 2, "{alias}: retained alternatives");
        assert!(conditions.iter().any(Vec::is_empty));
        assert!(conditions.contains(&vec![SqlViewKeyCondition::Unknown]));
    }
}

#[test]
fn natural_full_join_work_stays_bounded_per_candidate() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-dependency-work/natural-full-joins.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    assert_eq!(statements.len(), 2);
    for (position, statement) in statements.iter().enumerate() {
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
        let dependencies: Vec<_> = scope.lateral_outputs["d"]
            .for_column(Some("lookup"))
            .filter(|dependency| dependency.index == 0)
            .map(|dependency| dependency.conditions)
            .collect();
        assert!(dependencies.iter().any(Vec::is_empty));
        assert!(
            dependencies.len() <= MAX_ALTERNATIVES_PER_CANDIDATE,
            "retained alternatives: {}",
            dependencies.len()
        );
        if position == 0 {
            assert!(dependencies
                .iter()
                .any(|guards| guards.iter().any(|guard| matches!(
                    guard,
                    SqlViewKeyCondition::Column { peer, column, present: false }
                        if peer.relation == "catalog_one" && column == "k"
                ))));
            for guards in &dependencies {
                assert!(
                    !guards.iter().any(|guard| match guard {
                        SqlViewKeyCondition::Column {
                            peer,
                            column,
                            present: true,
                        } => guards.contains(&SqlViewKeyCondition::Column {
                            peer: peer.clone(),
                            column: column.clone(),
                            present: false,
                        },),
                        _ => false,
                    }),
                    "{guards:?}"
                );
            }
        } else {
            assert!(dependencies.contains(&vec![SqlViewKeyCondition::Unknown]));
        }
    }
}
