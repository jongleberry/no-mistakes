use no_mistakes::codebase::check_facts::{
    collect_check_facts, collect_check_facts_with_supplemental_call_sites, CheckFactPlan,
};
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::codebase::ts_source::{discover_files, FileInventory, SourceStore};
use no_mistakes_core::codebase::rules::{run_check, run_check_with_facts};
use std::path::PathBuf;
use std::sync::Arc;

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

#[test]
fn supplemental_nested_controls_preserve_their_scoped_facts() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links/fixture"),
    );
    let jsx = root.join("variants.jsx");
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        std::slice::from_ref(&jsx),
    ))));
    let plan = CheckFactPlan {
        nested_control_paths: Arc::new([jsx.clone()].into_iter().collect()),
        ..Default::default()
    };
    let facts = collect_check_facts_with_supplemental_call_sites(
        &no_mistakes::codebase::analysis_session::AnalysisSession::disabled(),
        &root,
        (Vec::new(), Vec::new()),
        Vec::new(),
        plan,
        None,
        sources,
    );
    let locations = facts
        .ts
        .get(&jsx)
        .and_then(|file| file.nested_controls.as_deref())
        .and_then(|payload| {
            payload.downcast_ref::<no_mistakes_rules_web::nested_controls::extract::FileControls>()
        })
        .expect("supplemental nested-control facts");
    assert!(locations.has_location_on_line(9));
    assert_eq!(facts.stats.files_parsed, 1);
    assert!(facts.files().is_empty());
    assert!(facts.graph_file_universe().is_empty());
}
