use super::refs::qualifier_and_column;
use sqlparser::ast::Ident;

#[test]
fn a_single_part_is_not_a_qualified_column() {
    assert!(qualifier_and_column(&[Ident::new("account_id")]).is_none());
}

#[test]
fn intersect_combines_join_scoped_and_deferred_clauses() {
    use super::sets::intersect;
    use super::Cols;
    use std::collections::BTreeSet;

    let mut left = Cols::default();
    left.proven.insert("p".into());
    left.join_scoped
        .entry("js".into())
        .or_default()
        .insert((vec![1], BTreeSet::from(["x".into()])));
    left.join_scoped
        .entry("jq".into())
        .or_default()
        .insert((vec![1], BTreeSet::from(["x".into()])));
    left.join_scoped
        .entry("ju".into())
        .or_default()
        .insert((vec![1], BTreeSet::from(["x".into()])));

    let mut right = Cols::default();
    right.proven.insert("p".into());
    right
        .join_scoped
        .entry("js".into())
        .or_default()
        .insert((vec![2], BTreeSet::from(["y".into()])));
    right
        .deferred
        .entry("jq".into())
        .or_default()
        .insert((true, BTreeSet::from(["y".into()])));
    right
        .deferred
        .entry("ju".into())
        .or_default()
        .insert((false, BTreeSet::from(["y".into()])));

    let out = intersect(left, right);
    assert!(out.proven.contains("p"));
    assert!(out.join_scoped.contains_key("js"));
    assert!(out.join_scoped.contains_key("jq"));
    assert!(out.deferred.contains_key("ju"));
}
