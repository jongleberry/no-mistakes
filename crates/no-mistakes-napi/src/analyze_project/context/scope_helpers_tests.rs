use super::*;

#[test]
fn string_option_rejects_non_string_values() {
    let request: AnalyzeReportRequest = serde_json::from_value(serde_json::json!({
        "type": "symbols",
        "root": 1
    }))
    .unwrap();

    assert_eq!(
        string_option(&request, "root").unwrap_err().to_string(),
        "root must be a string"
    );
}

#[test]
fn distinct_check_bases_use_distinct_scope_keys() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/simple/fixture");
    let prepared: AnalyzeProjectOptions = serde_json::from_value(serde_json::json!({
        "root": root,
        "reports": [
            {"type": "check", "base": "HEAD"},
            {"type": "check", "base": "HEAD~1"},
            {"type": "check", "base": "  "}
        ]
    }))
    .unwrap();
    let head = effective_scope(&prepared.reports[0], &prepared).unwrap();
    let parent = effective_scope(&prepared.reports[1], &prepared).unwrap();
    let blank = effective_scope(&prepared.reports[2], &prepared).unwrap();
    assert_eq!(head.key.base.as_deref(), Some("HEAD"));
    assert_eq!(parent.key.base.as_deref(), Some("HEAD~1"));
    assert_eq!(blank.key.base, None);
    assert_ne!(head.key, parent.key);
}

#[test]
fn effective_path_handles_relative_absolute_and_missing_values() {
    let root = Path::new("/repo");
    assert_eq!(
        effective_path(root, Some("src/../app.ts")),
        Some(PathBuf::from("/repo/app.ts"))
    );
    assert_eq!(
        effective_path(root, Some("/other/app.ts")),
        Some(PathBuf::from("/other/app.ts"))
    );
    assert_eq!(effective_path(root, None), None);
}

#[test]
fn integration_route_demand_preserves_sibling_file_scope() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/playwright/integration-route-coverage"),
    );
    let traversal = SharedTraversalContext::prepare_with_framework_plan(
        root,
        None,
        None,
        GraphBuildPlan {
            imports: true,
            playwright_routes: true,
            ..Default::default()
        },
        Default::default(),
    )
    .unwrap();
    let mut settings = traversal.prepared_graph().playwright_settings()[0].clone();
    settings.route_coverage_sources.clear();
    let sibling = PreparedPlaywrightView {
        settings,
        fact_plan: Default::default(),
    };
    let views = HashMap::from([("sibling".to_string(), sibling)]);
    let mut files = Vec::new();
    let plan =
        merge_playwright_fact_files(&traversal, None, &views, &Default::default(), &mut files)
            .unwrap();
    assert!(files.is_empty());
    assert!(plan.integration_route_settings().next().is_some());
    assert!(missing_route_plan(&traversal, Some(&plan)).is_none());
}
