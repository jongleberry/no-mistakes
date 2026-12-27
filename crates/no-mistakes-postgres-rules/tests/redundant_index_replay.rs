use super::*;

#[test]
fn identical_indexes_count_surviving_primary_keys() {
    let (root, facts) = load_scenario_dir("identical");
    let refs: Vec<_> = facts.iter().collect();
    let found = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert!(found
        .iter()
        .any(|f| f.target.as_deref() == Some("orders.orders_id_plain")));
}

#[test]
fn identical_indexes_follow_constraint_origins_and_search_paths() {
    let (root, facts) = load_scenario_dir("identical-replay");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    let expected = [
        "split.split_id",
        "split.split_slug",
        "split.split_code",
        "split.split_num",
        "guarded.guarded_id",
        "altered.altered_id",
        "changed.changed_id",
        "backwards.backwards_id",
        "scoped.scoped_id",
        "scoped.scoped_b",
        "public.dumped.dumped_id",
        "public.dumped.dumped_b",
    ];
    assert_eq!(findings.len(), expected.len(), "{findings:#?}");
    for target in expected {
        assert!(
            findings.iter().any(|f| f.target.as_deref() == Some(target)),
            "{target}: {findings:#?}"
        );
    }
}
