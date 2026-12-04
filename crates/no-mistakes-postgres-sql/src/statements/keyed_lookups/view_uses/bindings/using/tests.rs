use super::super::super::{key::KeyProof, Candidate};
use super::UsingSource;
use crate::fx::FxHashSet;
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use std::sync::Arc;

#[test]
fn sources_of_a_merged_column_share_one_operand_layout() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/using-ownership.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected a saved SELECT");
    };
    let scope = super::super::collect_bindings(
        query.body.as_select().unwrap(),
        false,
        &(),
        &[],
        &mut Vec::new(),
        &mut FxHashSet::default(),
    );
    let sources: &[UsingSource] = &scope.using_aliases["merged"]["id"];
    assert!(!super::catalog_only(sources));
    let [left, peer] = sources else {
        panic!("expected two physical sources in the left operand");
    };
    assert!(Arc::ptr_eq(&left.operand, &peer.operand));
    assert_eq!(left.read("id").scopes[0].peers, ["no_alias_columns"]);
    assert_eq!(peer.read("id").scopes[0].peers, ["view_people"]);

    let aliased = crate::statement_facts::SqlAliasedViewPeer {
        relation: "view_people".to_owned(),
        column_aliases: vec!["id".to_owned()],
    };
    let right = crate::statement_facts::SqlNaturalJoinPeers {
        aliased_relations: vec![aliased.clone()],
        ..Default::default()
    };
    let mut unmerged = super::UsingSources::from([
        ("id".to_owned(), vec![left.clone()]),
        ("score".to_owned(), vec![left.clone()]),
    ]);
    super::keep_unmerged_left(&mut unmerged, &mut super::UsingSources::new(), &right);
    assert!(!unmerged.contains_key("id"));
    assert_eq!(
        unmerged["score"][0].read("score").scopes[0].aliased_peers,
        [aliased]
    );
}

#[test]
fn merged_id_predicates_require_equality_preserving_peers() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/merged-id-equality.sql"
    ));
    assert_eq!(
        fixture_key_proofs(sql, |view| view.key_proof != KeyProof::None
            || !view.column_keys.is_empty()
            || !view.qualified_peer_keys.is_empty()),
        [false, true, false, false, true]
    );
}

#[test]
fn predicates_constrain_the_retained_using_source() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/merged-ids.sql"
    ));
    assert_eq!(
        fixture_key_proofs(sql, |view| view.key_proof == KeyProof::Qualified),
        [true, true, true, false, false, true, true, true, false, true, true]
    );
}

#[test]
fn lateral_key_proofs_follow_merged_names_and_row_selection() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/lateral-row-selection.sql"
    ));
    assert_eq!(
        fixture_key_proofs(sql, |view| view.key_proof == KeyProof::Qualified
            || !view.column_keys.is_empty()
            || !view.qualified_peer_keys.is_empty()),
        [
            false, false, false, true, false, true, true, false, false, false, true, true, true,
            false, true, true, false, false, true, false, true, false, false, false, true, true,
            false, false, false, true, false, true, false, true, true, true, false, false, true,
            false, true, true, false, true, false, true
        ]
    );
}

fn fixture_key_proofs(sql: &str, has_key: impl Fn(&Candidate) -> bool) -> Vec<bool> {
    Parser::parse_sql(&PostgreSqlDialect {}, sql)
        .unwrap()
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let mut candidates = Vec::new();
            super::super::collect_bindings(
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
            has_key(view)
        })
        .collect()
}

#[test]
fn review_round_fixes_preserve_alias_using_and_merged_using_exclusions() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/review-round-fixes.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let check = |index: usize| {
        let Statement::Query(query) = &statements[index] else {
            panic!("expected query {index}");
        };
        let mut candidates = Vec::new();
        super::super::collect_bindings(
            query.body.as_select().unwrap(),
            false,
            &(),
            &[],
            &mut candidates,
            &mut FxHashSet::default(),
        );
        candidates[0].key_proof != KeyProof::None
    };
    assert!(!check(0), "USING(id) must map q.id to v.id AS other");
    assert!(!check(1), "q.id in WHERE must map to v.id AS other");
    assert!(check(2), "q.x in WHERE maps to 1 AS id");
}
