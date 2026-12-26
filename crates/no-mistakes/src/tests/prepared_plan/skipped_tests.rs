use super::super::tests::framework_args;
use super::super::PreparedTestPlanRequest;
use crate::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use crate::tests::TestFramework;
use std::path::PathBuf;

#[test]
fn cargo_scoped_and_repository_plans_skip_build_output_warning_without_import_facts() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/cargo-build-output-warning");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "init");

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
    let scoped_plan =
        crate::tests::plan::generate_plan_with_prepared(&scoped, &scoped_request, None).unwrap();
    assert!(!scoped_plan.fallback_triggered);
    assert_eq!(scoped_plan.selected_tests.len(), 1);
    assert_eq!(scoped_plan.selected_tests[0].test_file, "src/lib.rs");
    assert!(
        scoped_plan.warnings.is_empty(),
        "{:#?}",
        scoped_plan.warnings
    );

    let mut repo_only = scoped.clone();
    repo_only.config = Some(root.join("repo-only.yml"));
    let repo_request = PreparedTestPlanRequest::prepare(&repo_only).unwrap();
    let repo_plan =
        crate::tests::plan::generate_plan_with_prepared(&repo_only, &repo_request, None).unwrap();
    assert!(!repo_plan.fallback_triggered);
    assert_eq!(repo_plan.selected_tests.len(), 1);
    assert_eq!(repo_plan.selected_tests[0].test_file, "src/lib.rs");
    assert!(repo_plan.warnings.is_empty(), "{:#?}", repo_plan.warnings);

    let mut vitest = framework_args(&root, TestFramework::Vitest);
    vitest.changed_file = vec![root.join("web/catalog.ts")];
    let vitest_request = PreparedTestPlanRequest::prepare(&vitest).unwrap();
    let vitest_plan =
        crate::tests::plan::generate_plan_with_prepared(&vitest, &vitest_request, None).unwrap();
    assert!(
        vitest_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "build-output-imports-skipped"),
        "{:#?}",
        vitest_plan.warnings
    );
}
