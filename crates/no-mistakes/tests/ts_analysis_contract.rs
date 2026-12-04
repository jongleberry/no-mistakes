use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::rules::source_store_for_files;
use no_mistakes::codebase::ts_resolver::{
    normalize_path, ScopedImportResolver, TsConfigCatalog, VisiblePathLookup,
};
use no_mistakes::diagnostics::{InvocationGuard, InvocationObserver};
use no_mistakes::routes::collect_routes;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn session_sources_and_hooks_bridge_ts_analysis_resolution_and_routes() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    // Process-wide hooks registered by #[ctor] forward the active observer into ts-analysis.
    let observer = InvocationObserver::new(true);
    let _guard = InvocationGuard::install(observer.clone());
    let hook_observer = no_mistakes_ts_analysis::hooks::current_observer()
        .expect("no-mistakes must register ts-analysis hooks on load");
    hook_observer.increment("ts_analysis.contract_probe", 1);
    assert_eq!(
        observer.snapshot().work.get("ts_analysis.contract_probe"),
        Some(&1)
    );

    // AnalysisSession (ResolverSession) + SourceStore (SourceAccess) + IndexedWorkspaceMap
    // drive workspace tsconfig catalog construction and scoped import resolution.
    let workspace_root = normalize_path(&repo_root.join("fixtures/tsconfig/workspace-resolution"));
    let session = AnalysisSession::new(Some(observer));
    let visible = session.visible_paths(&workspace_root);
    let visible_paths = visible.paths_for(&workspace_root);
    let visible_set: HashSet<PathBuf> = visible_paths.iter().cloned().collect();
    let workspace = session.workspace(&workspace_root);
    let sources = source_store_for_files(visible_paths.as_slice());
    let catalog = TsConfigCatalog::from_visible_and_sources_with_workspace(
        &workspace_root,
        std::slice::from_ref(&workspace_root),
        visible_paths.as_slice(),
        &sources,
        workspace.as_ref(),
    );
    let resolver = ScopedImportResolver::new_in_session(
        &catalog,
        &visible_set as &dyn VisiblePathLookup,
        session.as_ref(),
    );
    let entry = workspace_root.join("apps/web/src/entry.ts");
    let runtime = resolver
        .resolve("@runtime/value", &entry)
        .expect("@runtime/value alias should resolve");
    assert_eq!(
        normalize_path(&runtime),
        workspace_root.join("apps/web/src/runtime/value.ts")
    );
    let shared = resolver
        .resolve("@shared/message", &entry)
        .expect("@shared/message workspace alias should resolve");
    assert_eq!(
        normalize_path(&shared),
        workspace_root.join("packages/shared/src/message.ts")
    );

    // collect_routes exercises the AnalysisHooks::discover_visible_paths seam.
    let routes_root = normalize_path(&repo_root.join("fixtures/gitignore/non-git-discovery/app"));
    let routes = collect_routes(&routes_root, &["page"]);
    let patterns: Vec<&str> = routes.iter().map(|route| route.pattern.as_str()).collect();
    assert!(
        patterns.contains(&"/"),
        "expected root page route in {patterns:?}"
    );
}

#[test]
fn queue_check_reports_debounce_abstentions_from_prepared_bindings() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/debounce-ttl-dynamic/fixture");
    let fixture = crate::saved_fixture::materialize_path(&source);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "queues", "--root"])
        .arg(fixture.path())
        .args(["--format", "json", "check", "--include-diagnostics"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["findings"], serde_json::json!([]));
    let expected = [7, 9, 16].map(|line| serde_json::json!({
        "severity": "warning",
        "file": "enqueue.ts",
        "line": line,
        "message": "debounce-ttl was not judged because deduplication options are not statically known"
    }));
    assert_eq!(report["diagnostics"], serde_json::json!(expected));
}

#[test]
fn check_reports_each_duplicate_selector_occurrence() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-unique-test-ids/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--jobs", "1", "--root"])
        .arg(root)
        .output()
        .expect("run check");
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let findings = report["rules"].as_array().expect("rule findings");
    let occurrences: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().unwrap(),
                finding["target"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        occurrences,
        [
            (
                "playwright-unique-test-ids",
                "data-testid=save",
                "web/app/page.tsx",
                4
            ),
            (
                "playwright-unique-test-ids",
                "data-testid=save",
                "web/app/page.tsx",
                5
            ),
        ]
    );
}
