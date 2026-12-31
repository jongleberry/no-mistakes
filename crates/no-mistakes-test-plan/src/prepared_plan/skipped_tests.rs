use super::super::tests::framework_args;
use super::super::PreparedTestPlanRequest;
use no_mistakes_core::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use no_mistakes_core::tests::TestFramework;
use std::path::PathBuf;

#[test]
fn cargo_scoped_plan_skips_build_output_warning_without_import_facts() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/cargo-build-output-warning");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "init");

    let mut scoped = framework_args(&root, TestFramework::Cargo);
    scoped.changed_file = vec![root.join("web/catalog.ts")];
    let scoped_request = PreparedTestPlanRequest::prepare(&scoped).unwrap();
    let discovery = super::discovery_lookup(&scoped_request);
    let unrequested = collect_ts_facts(&[root.join("web/catalog.ts")], TsFactPlan::default());
    assert!(super::warning(
        &scoped_request,
        TsFactPlan::default(),
        &discovery,
        &discovery,
        &unrequested,
    )
    .is_none());
}
