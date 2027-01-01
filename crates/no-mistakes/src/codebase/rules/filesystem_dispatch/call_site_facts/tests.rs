use super::*;

#[test]
fn duplicate_body_call_site_facts_keep_empty_application_selections() {
    let fixture = crate::test_support::rule_fixture_root("test-no-duplicate-bodies");
    let root = fixture.parent().unwrap().join("selection");
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &[]);
    let sources = snapshot.source_store_for(&root);
    let facts = prepare_call_site_facts(&root, &config, &[], &sources, None)
        .unwrap()
        .expect("empty applications still have prepared selections");
    assert!(facts.test_body_selection.is_some());
    assert!(facts.ts.is_empty());
}
