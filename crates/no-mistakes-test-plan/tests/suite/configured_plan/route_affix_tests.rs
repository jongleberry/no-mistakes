use super::tests::vitest_setup_args;
use std::path::PathBuf;

fn planned(changed: &str) -> Vec<String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/route-plan-affixes")
        .canonicalize()
        .unwrap();
    let mut args = vitest_setup_args(root, vec![changed.into()]);
    // Observe every selected file even when the catch-all matches the whole fixture.
    args.limit_percent = Some(100.0);
    let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
    assert!(!plan.fallback_triggered, "{plan:?}");
    let mut files: Vec<_> = plan
        .selected_tests
        .into_iter()
        .map(|t| t.test_file)
        .collect();
    files.sort();
    files
}

#[test]
fn route_affix_filters_only_impossible_paths() {
    assert_eq!(
        planned("api/posts.ts"),
        [
            "src/computed-md.test.ts",
            "src/computed.test.ts",
            "src/encoded.test.ts",
            "src/literal.test.ts",
            "src/unicode.test.ts",
            "src/version.test.ts",
        ]
    );
    assert_eq!(
        planned("api/version.ts"),
        [
            "src/computed-md.test.ts",
            "src/computed.test.ts",
            "src/version.test.ts",
        ]
    );
}

#[test]
fn route_affix_does_not_narrow_a_sibling_catch_all() {
    assert_eq!(
        planned("api/all.ts"),
        [
            "src/bare.test.ts",
            "src/computed-json.test.ts",
            "src/computed-md.test.ts",
            "src/computed.test.ts",
            "src/encoded.test.ts",
            "src/json.test.ts",
            "src/literal.test.ts",
            "src/nested.test.ts",
            "src/unicode.test.ts",
            "src/version.test.ts",
        ]
    );
}

#[test]
fn route_affix_computed_tail_prefers_plain_sibling() {
    assert_eq!(
        planned("api/markdown.ts"),
        [
            "src/review-computed-md.test.ts",
            "src/review-literal.test.ts"
        ]
    );
    assert_eq!(
        planned("api/review.ts"),
        [
            "src/review-computed-md.test.ts",
            "src/review-computed.test.ts",
            "src/review-literal.test.ts",
        ]
    );
}

#[test]
fn route_affix_navigation_prefers_configured_page() {
    assert_eq!(planned("api/guide.ts"), ["src/guide-literal.test.ts"]);
    assert!(planned("web/app/(group)/guide/[id]/page.tsx")
        .iter()
        .any(|test| test == "src/guide.test.ts"));
}
