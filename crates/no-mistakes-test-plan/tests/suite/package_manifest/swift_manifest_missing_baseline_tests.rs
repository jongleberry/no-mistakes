use super::swift_manifest_changes_tests::{dependency_group, plan_args};
use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use std::path::PathBuf;

#[test]
fn missing_baseline_branches_seed_only_the_edited_manifest_target() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-manifest-target-edit");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    let manifest = root.join("helpers/Package.swift");
    let cases = [
        ("no-base", None, None),
        ("unreadable-base", Some("absent"), None),
        (
            "diff-only",
            Some("HEAD"),
            Some("diff --git a/helpers/Package.swift b/helpers/Package.swift\n"),
        ),
    ];
    for (label, base, diff_content) in cases {
        let mut args = plan_args(&root, manifest.clone(), base, false);
        args.environment = "ci".to_string();
        args.limit_percent = Some(100.0);
        args.diff_content = diff_content.map(str::to_string);
        if diff_content.is_some() {
            args.changed_file.clear();
        }
        let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
        assert!(!plan.fallback_triggered, "{label}: {plan:#?}");
        assert!(
            plan.warnings
                .iter()
                .any(|w| w.r#type == "swift-manifest-no-baseline"),
            "{label}: missing swift-manifest-no-baseline warning: {plan:#?}"
        );
        assert_eq!(
            dependency_group(&plan),
            ["helpers/Tests/HelpersTests/ProofTests.swift"],
            "{label}: {plan:#?}"
        );
        assert!(
            !plan
                .selected_tests
                .iter()
                .any(|t| t.test_file == "unrelated/Tests/UnrelatedTests/UnrelatedTests.swift"),
            "{label}: unrelated target selected: {plan:#?}"
        );
    }
}
