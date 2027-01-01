use no_mistakes::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::codebase::ts_source::discover_files;
use no_mistakes_core::codebase::rules::{run_check, run_check_with_facts};
use std::path::PathBuf;

fn fixture(path: &str) -> PathBuf {
    let mut parts = path.splitn(3, '/');
    let category = parts.next().unwrap_or(path);
    let sub = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases")
        .join(category)
        .join(sub)
        .join("fixture");
    if !rest.is_empty() {
        p = p.join(rest);
    }
    normalize_path(&p)
}

#[test]
fn run_check_executes_storybook_rule() {
    let root = fixture("rules/require-storybook-stories/covered");
    let findings = run_check(&root, None, None).unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn run_check_with_facts_executes_storybook_rule() {
    let root = fixture("rules/require-storybook-stories/covered");
    let files = discover_files(&root, &[]);
    let facts = collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            symbols: true,
            react: true,
            storybook: true,
            source: true,
            dynamic_imports: true,
            ..Default::default()
        },
    );
    let findings = run_check_with_facts(&root, None, None, &facts).unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn aggregate_check_propagates_nextjs_api_route_missing_source_error() {
    let root = fixture("codebase-analysis/no-nextjs-api-routes");
    let shared = collect_check_facts(&root, discover_files(&root, &[]), CheckFactPlan::default());

    let error = run_check_with_facts(&root, None, None, &shared).unwrap_err();

    assert_eq!(
        error.to_string(),
        format!(
            "nextjs-no-api-routes requires source facts for {}",
            root.join("web/app/api/disabled/route.ts").display()
        )
    );
}

#[test]
fn aggregate_check_propagates_nextjs_caching_missing_source_error() {
    let root = fixture("codebase-analysis/no-nextjs-caching");
    let shared = collect_check_facts(
        &root,
        vec![root.join("web/app/bad.ts")],
        CheckFactPlan::default(),
    );

    let error = run_check_with_facts(&root, None, None, &shared).unwrap_err();

    assert_eq!(
        error.to_string(),
        format!(
            "nextjs-no-caching requires source facts for {}",
            root.join("web/app/bad.ts").display()
        )
    );
}
