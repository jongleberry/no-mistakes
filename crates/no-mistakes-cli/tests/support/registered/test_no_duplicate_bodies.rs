use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::rules::analysis_policy::prepare_rule_analysis;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::rules::test_no_duplicate_bodies::{
    check_prepared, check_with_files, TestBodySelection, RULE_ID,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_core::diagnostics::InvocationObserver;
use no_mistakes_core::test_support::rule_fixture_root;
use no_mistakes_rules_testing::test_no_duplicate_bodies::groups;
use std::sync::Arc;

#[test]
fn keeps_selected_test_files_in_raw_path_order() {
    let root =
        normalize_path(&rule_fixture_root("test-no-duplicate-bodies").with_file_name("path-order"));
    let config = load_v2_config(&root, None).unwrap();
    let candidates = ["a/first.test.js", "a-b/second.test.js"].map(|path| root.join(path));
    let files = FileInventory::from_paths(&candidates).paths();
    let sources = source_store_for_files(&files);
    let selection = TestBodySelection::prepare(&root, &config, &files, &sources).unwrap();
    let mut plan = CheckFactPlan::default();
    selection.configure_plan(&mut plan);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.as_ref().clone(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    let findings =
        check_prepared(&root, &config, &files, Some(&facts), &sources, None, false).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("a/first.test.js"));
    assert!(findings[0].message.contains("a-b/second.test.js"));
}

#[test]
fn filtered_dispatch_uses_the_remaining_applications_selection() {
    let root = normalize_path(&rule_fixture_root(RULE_ID).with_file_name("selection"));
    let mut config = load_v2_config(&root, None).unwrap();
    let files = ["first.test.js", "second.test.js"].map(|path| root.join(path));
    let observer = InvocationObserver::new(true);
    let sources = Arc::new(SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(observer.clone()),
    ));
    let selection = TestBodySelection::prepare(&root, &config, &files, &sources).unwrap();
    let mut plan = CheckFactPlan::default();
    selection.configure_plan(&mut plan);
    let mut facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.to_vec(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );

    // analyzeProject resolves analysis settings after preparing the selection.
    prepare_rule_analysis(&root, &mut config, &files, &sources).unwrap();
    let all = check_prepared(&root, &config, &files, Some(&facts), &sources, None, false).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(
        observer.snapshot().work["test_no_duplicate_bodies.selections"],
        2
    );

    config.rules.remove(0);
    let findings =
        check_prepared(&root, &config, &files, Some(&facts), &sources, None, false).unwrap();
    assert!(findings.is_empty(), "{findings:?}");

    assert_eq!(
        observer.snapshot().work["test_no_duplicate_bodies.selections"],
        2
    );
    facts.test_body_selection = None;
    let fallback =
        check_prepared(&root, &config, &files, Some(&facts), &sources, None, false).unwrap();
    assert_eq!(findings, fallback);
}

#[test]
fn searches_once_per_distinct_body_in_a_multi_test_suite() {
    let root = normalize_path(
        &rule_fixture_root(RULE_ID)
            .with_file_name("review")
            .join("prefix-groups"),
    );
    let config = load_v2_config(&root, None).unwrap();
    groups::PREFIX_SEARCHES.with(|count| count.set(0));
    let findings = check_with_files(&root, &config, &[root.join("steps.test.js")]).unwrap();
    assert_eq!(findings.len(), 3);
    // Seven siblings, including three copies of the same body, plus a singleton suite.
    assert_eq!(groups::PREFIX_SEARCHES.with(|count| count.get()), 5);
}
