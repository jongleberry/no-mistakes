use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_config;
use no_mistakes_core::codebase::rules::{
    run_check, run_check_with_facts, try_canonical_graph_plan, RuleFinding, FORBIDDEN_DEPENDENCIES,
    REQUIRE_STORYBOOK_STORIES, TEST_NO_UNMOCKED_DYNAMIC_IMPORTS,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_core::test_support::{
    git_add_all, git_init, materialize_gitignore_fixture, materialize_saved_fixture,
};
use std::path::{Path, PathBuf};

fn has_finding(
    findings: &[RuleFinding],
    rule: &str,
    import: Option<&str>,
    target: Option<&str>,
) -> bool {
    findings.iter().any(|finding| {
        finding.rule == rule
            && finding.import.as_deref() == import
            && finding.target.as_deref() == target
    })
}

#[test]
fn generic_rule_runner_checks_server_route_client_boundary() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/fixture/fail");
    let findings = run_check(&root, Some(&root.join("no-mistakes.yml")), None).unwrap();

    assert_eq!(findings.len(), 1);
}

#[test]
fn standalone_rules_ignore_automatic_tsconfig_but_honor_explicit_ignored_config() {
    let fixture = materialize_gitignore_fixture("prepared-tsconfig");
    git_init(fixture.path());
    git_add_all(fixture.path());

    let automatic = run_check(fixture.path(), None, None).unwrap();
    assert!(has_finding(
        &automatic,
        TEST_NO_UNMOCKED_DYNAMIC_IMPORTS,
        Some("@lib/lazy"),
        None,
    ));
    assert!(has_finding(
        &automatic,
        REQUIRE_STORYBOOK_STORIES,
        None,
        Some("src/Button.tsx#Button"),
    ));
    assert!(!has_finding(
        &automatic,
        FORBIDDEN_DEPENDENCIES,
        None,
        Some("src/forbidden.ts"),
    ));

    let explicit = run_check(fixture.path(), None, Some(Path::new("tsconfig.json"))).unwrap();
    assert!(has_finding(
        &explicit,
        TEST_NO_UNMOCKED_DYNAMIC_IMPORTS,
        Some("@lib/lazy"),
        Some("src/lazy.ts"),
    ));
    assert!(!has_finding(
        &explicit,
        REQUIRE_STORYBOOK_STORIES,
        None,
        Some("src/Button.tsx#Button"),
    ));
    assert!(has_finding(
        &explicit,
        FORBIDDEN_DEPENDENCIES,
        Some("import"),
        Some("src/forbidden.ts"),
    ));
}

#[test]
fn run_check_executes_enabled_rule() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    );
    let findings = run_check(&root, None, None).unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("src/unmocked-child.mts")));
}

#[test]
fn run_check_with_facts_uses_package_tsconfig_aliases() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/monorepo-tsconfig-catalog");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().to_path_buf();
    let config = load_v2_config(&root, None).unwrap();
    let graph_plan = try_canonical_graph_plan(&config).unwrap().unwrap();
    let (graph, graph_context) =
        ts_fact_plan_and_context_for_plan_with_config(&root, graph_plan, None);
    let files = discover_files(&root, &[]);
    let facts = collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            graph,
            graph_context,
            ..Default::default()
        },
    );

    let findings = run_check_with_facts(&root, None, None, &facts).unwrap();
    assert!(findings.iter().any(|finding| {
        finding.rule == FORBIDDEN_DEPENDENCIES
            && finding.file == "packages/app/src/api.ts"
            && finding.target.as_deref() == Some("sharp")
    }));
    assert!(findings.iter().any(|finding| {
        finding.rule == TEST_NO_UNMOCKED_DYNAMIC_IMPORTS
            && finding.target.as_deref() == Some("packages/lib/src/lazy.ts")
    }));
}
