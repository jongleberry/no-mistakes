use super::tests::vitest_setup_args;
use std::path::PathBuf;

fn planned(changed: &str) -> Vec<String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/route-plan-affixes")
        .canonicalize()
        .unwrap();
    planned_in(root, changed)
}

fn planned_in(root: PathBuf, changed: &str) -> Vec<String> {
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
fn route_affix_computed_tail_keeps_suffixed_sibling() {
    assert_eq!(
        planned("api/markdown.ts"),
        [
            "src/review-computed-md.test.ts",
            "src/review-computed.test.ts",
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

fn sibling_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/route-sibling-methods")
        .canonicalize()
        .unwrap()
}

#[test]
fn route_sibling_methods_keep_post_callers_in_test_plans() {
    assert_eq!(
        planned_in(sibling_fixture(), "api/post.ts"),
        ["src/post.test.ts", "src/unknown.test.ts"]
    );
    assert_eq!(
        planned_in(sibling_fixture(), "api/guide.ts"),
        ["src/guide.test.ts"]
    );
}

#[test]
fn route_sibling_methods_only_reachable_handlers_can_displace_a_target() {
    use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
    use no_mistakes_core::codebase::ts_resolver::load_tsconfig;
    let root = sibling_fixture();
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let linked = |caller: &str, target: &str| {
        graph
            .dependents_of_node(&NodeId::file(root.join(target)))
            .into_iter()
            .flatten()
            .any(|(node, _)| node.as_file() == Some(root.join(caller).as_path()))
    };
    assert!(linked("src/guide.test.ts", "api/guide.ts"));
    let page = "web/app/(public)/guide/[id]/page.tsx";
    assert!(!linked("src/guide.test.ts", page));
    assert!(linked("src/probe.ts", page));
    assert!(linked("src/unknown.test.ts", "api/plain.ts"));
    assert!(linked("src/unknown.test.ts", "api/post.ts"));
    assert!(linked("src/probe.ts", "api/plain.ts"));
    assert!(linked("src/probe.ts", "api/head.ts"));
    assert!(linked("src/literal.ts", "api/head.ts"));
    assert!(linked("src/literal.ts", "api/plain.ts"));

    assert!(linked("src/catch.ts", "api/catch.ts"));
    assert!(linked("src/catch.ts", "api/head.ts"));
    assert!(linked("src/catch.ts", "api/plain.ts"));

    let get = "web/app/(reads)/check/[id]/route.ts";
    let head = "web/app/(api)/check/[slug]/route.ts";
    assert!(linked(head, get));
    assert!(!linked("src/probe.ts", get));
    assert!(linked("src/probe.ts", head));
}

#[test]
fn route_sibling_methods_warn_only_for_runtime_star_reexports() {
    let report =
        no_mistakes_core::server_routes::analyze_project(&sibling_fixture(), None, &[]).unwrap();
    let mut named: Vec<_> = report
        .routes
        .iter()
        .filter(|route| route.raw_path == "/named")
        .map(|route| route.method.as_str())
        .collect();
    named.sort_unstable();
    assert_eq!(named, ["get", "head"]);
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|warning| warning.message.contains("export *"))
        .map(|warning| (warning.file.as_str(), warning.line))
        .collect();
    assert_eq!(warnings, [("web/app/(api)/star/route.ts", 1)]);
}

#[test]
fn route_head_plan_keeps_explicit_handlers_and_get_alternatives() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/route-head")
        .canonicalize()
        .unwrap();
    for (scenario, handlers) in [
        ("extra", &["plain", "catch", "markdown"][..]),
        ("only", &["only"]),
        ("two", &["two", "all", "first", "second"]),
        ("other", &["other", "post"]),
        ("mounted", &["read", "headers", "fallback"]),
    ] {
        for handler in handlers {
            let changed = format!("api/{handler}.ts");
            let selected = planned_in(root.clone(), &changed);
            println!("{changed} -> {selected:?}");
            assert_eq!(selected, [format!("src/{scenario}.test.ts")], "{changed}");
        }
    }
    assert_eq!(planned_in(root, "api/hidden.ts"), ["src/other.test.ts"]);
}

#[test]
fn route_affix_navigation_stays_narrow_while_requests_stay_wide() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/navigation-page-vs-suffixed-route")
        .canonicalize()
        .unwrap();
    assert_eq!(
        planned_in(root.clone(), "api/plain.ts"),
        [
            "src/explicit-md.test.ts",
            "src/fetch-article.test.ts",
            "src/orphan.test.ts",
            "src/tutorial.test.ts",
        ]
    );
    assert_eq!(
        planned_in(root.clone(), "web/app/article/[id]/page.tsx"),
        [
            "src/card.test.ts",
            "src/explicit-md.test.ts",
            "src/fetch-article.test.ts",
        ]
    );
    assert_eq!(
        planned_in(root.clone(), "web/app/guide/[id]/page.tsx"),
        ["src/guide-card.test.ts"]
    );
    assert_eq!(
        planned_in(root.clone(), "web/app/user/[id]/page.tsx"),
        ["src/user-link.test.ts", "src/user-nav-item.test.ts"]
    );
    assert_eq!(
        planned_in(root, "web/app/docs/[...slug]/page.tsx"),
        ["src/docs-link.test.ts"]
    );

    let fr_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/navigation-page-vs-suffixed-route-frontend-root")
        .canonicalize()
        .unwrap();
    assert_eq!(
        planned_in(fr_root.clone(), "api/plain.ts"),
        ["src/fetch-article.test.ts"]
    );
    assert_eq!(
        planned_in(fr_root, "web/app/article/[id]/page.tsx"),
        ["src/card.test.ts", "src/fetch-article.test.ts"]
    );
}

#[test]
fn configured_http_head_plan_keeps_non_matching_shape_get_route() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/head-route-shape")
        .canonicalize()
        .unwrap();
    let review_plan = planned_in(root.clone(), "api/review-get.ts");
    assert!(
        review_plan
            .iter()
            .any(|t| t == "src/configured-review.test.ts"),
        "expected configured-review.test.ts in {review_plan:?}"
    );
    let exact_head_plan = planned_in(root.clone(), "api/exact-head.ts");
    assert!(
        exact_head_plan
            .iter()
            .any(|t| t == "src/configured-exact.test.ts"),
        "expected configured-exact.test.ts in {exact_head_plan:?}"
    );
    let exact_get_plan = planned_in(root, "api/exact-get.ts");
    assert!(
        !exact_get_plan
            .iter()
            .any(|t| t == "src/configured-exact.test.ts"),
        "exact HEAD should suppress exact GET in {exact_get_plan:?}"
    );
}
