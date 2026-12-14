use super::super::parse::parse_from_path;
use super::super::{load_selected, GraphProjects};
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::EdgeKind;
use crate::codebase::playwright_hooks::{PlaywrightGraphScope, PlaywrightSelectorEdgeInputs};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::{discover_files, VisiblePathSnapshot};
use crate::integration_tests::BrowserSetting;
use crate::playwright::config::test_support::load_settings;
use crate::playwright::graph::{
    collect_playwright_route_edges_from_snapshot, collect_playwright_selector_edges_with_graph,
};
use std::path::Path;

fn overrides_fixture_root() -> std::path::PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/playwright-browser-setting-overrides/fixture",
        ),
    )
}

#[test]
fn browser_setting_overrides_match_in_standalone_and_graph_projections() {
    let root = overrides_fixture_root();
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));

    let standalone_path = root.join("standalone.config.ts");
    let standalone_source = std::fs::read_to_string(&standalone_path).unwrap();
    let standalone = parse_from_path(&standalone_source, &standalone_path, &root).unwrap();
    let recovered = load_selected(
        &root,
        &["playwright.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();

    let expected = [
        (
            "opaque-before",
            Some("https://restored.invalid"),
            Some("data-restored"),
        ),
        ("opaque-after", None, None),
        ("top-level-opaque-after", None, None),
        ("getter-after-spread", None, None),
        (
            "restored-later",
            Some("https://restored.invalid"),
            Some("data-restored"),
        ),
        ("helper-not-evaluated", None, None),
        ("helper-spread-not-evaluated", None, None),
        (
            "root-inherited",
            Some("https://root.invalid"),
            Some("data-root"),
        ),
    ];

    for projects in [&standalone.projects, &recovered.projects] {
        let actual: Vec<_> = projects
            .iter()
            .map(|p| {
                (
                    p.name.as_deref().unwrap_or(""),
                    p.base_url.as_deref(),
                    p.test_id_attribute.as_deref(),
                )
            })
            .collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn obscured_projects_lose_route_and_selector_attribution_without_evaluating_helpers() {
    let root = overrides_fixture_root();
    let all_files = discover_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &all_files);
    let tsconfig = TsConfig::default();
    let settings = load_settings(&root, None, &[], None).unwrap();
    let interner = PathInterner::new();
    let scope = PlaywrightGraphScope {
        settings: std::slice::from_ref(&settings),
        unresolved: None,
    };

    let routes = crate::playwright::analysis::pipeline_routes::shared_playwright_routes(
        &root, &settings, None, &snapshot,
    );
    assert!(!routes.is_empty(), "expected /orders route under app/");
    let (discovered, _) = crate::playwright::analysis::pipeline_setup::discover_graph_tests(
        &root,
        &settings,
        None,
        &snapshot,
        Some((&tsconfig, None, None)),
    )
    .unwrap();
    assert_eq!(discovered.len(), 8);

    let route_edges = collect_playwright_route_edges_from_snapshot(
        &root,
        None,
        &all_files,
        None,
        (&snapshot, &tsconfig, None),
        scope,
        &interner,
    );
    let selector_edges = collect_playwright_selector_edges_with_graph(
        &root,
        None,
        PlaywrightSelectorEdgeInputs {
            all_files: &all_files,
            facts: None,
            partial_graph: None,
            catalog: None,
            graph_tsconfig: Some(&tsconfig),
            snapshot: &snapshot,
            prepared_settings: scope,
            interner: &interner,
        },
    )
    .unwrap();

    let collect_routes = |edges: &[crate::codebase::dependencies::graph::Edge]| {
        let mut paths: Vec<String> = edges
            .iter()
            .filter(|edge| edge.2 == EdgeKind::RouteTest)
            .map(|edge| {
                edge.0
                    .as_file()
                    .unwrap()
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        paths.sort();
        paths.dedup();
        paths
    };

    assert_eq!(
        collect_routes(&route_edges),
        vec![
            "e2e/opaque-before/route.spec.ts".to_string(),
            "e2e/restored-later/route.spec.ts".to_string(),
            "e2e/root-inherited/route.spec.ts".to_string(),
        ]
    );

    let targets_for = |spec: &str| {
        let mut targets: Vec<String> = selector_edges
            .iter()
            .filter(|edge| edge.2 == EdgeKind::Selector)
            .filter(|edge| {
                edge.0.as_file().unwrap().strip_prefix(&root).unwrap() == Path::new(spec)
            })
            .map(|edge| {
                edge.1
                    .as_file()
                    .unwrap()
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        targets.sort();
        targets.dedup();
        targets
    };
    assert_eq!(
        targets_for("e2e/opaque-before/route.spec.ts"),
        vec!["app/components/RestoredBtn.tsx"]
    );
    assert_eq!(
        targets_for("e2e/restored-later/route.spec.ts"),
        vec!["app/components/RestoredBtn.tsx"]
    );
    assert_eq!(
        targets_for("e2e/root-inherited/route.spec.ts"),
        vec!["app/components/RootBtn.tsx"]
    );
    for obscured_spec in [
        "e2e/opaque-after/route.spec.ts",
        "e2e/top-level-opaque-after/route.spec.ts",
        "e2e/getter-after-spread/route.spec.ts",
        "e2e/helper/route.spec.ts",
        "e2e/helper-spread/route.spec.ts",
    ] {
        assert_eq!(
            targets_for(obscured_spec),
            vec![
                "app/components/FallbackBtn.tsx",
                "app/components/RestoredBtn.tsx",
                "app/components/RootBtn.tsx",
                "app/components/StaleBtn.tsx",
            ],
            "obscured spec {obscured_spec} must use configured fallback rather than stale/root override"
        );
    }
}

#[test]
fn browser_setting_accessors_and_computed_use_keys_invalidate_earlier_literals() {
    let source = r#"
const dynKey = getKey();
export default {
  use: { baseURL: "https://root.invalid", testIdAttribute: "data-root" },
  projects: [
    { name: "use-getter-after", use: { baseURL: "https://stale.invalid" }, get use() { return {}; } },
    { name: "direct-getter", baseURL: "https://stale.invalid", get baseURL() { return "x"; }, get testIdAttribute() { return "y"; } },
    { name: "computed-use", use: { baseURL: "https://stale.invalid", [dynKey]: "x" } },
    { name: "computed-root", baseURL: "https://stale.invalid", testIdAttribute: "data-stale", [dynKey]: "x", testDir: "e2e", testMatch: "**/*.spec.ts", testIgnore: [] },
  ],
};
"#;
    let parsed = parse_from_path(
        source,
        Path::new("playwright.config.ts"),
        Path::new("/repo"),
    )
    .unwrap();
    for project in &parsed.projects {
        assert_eq!(project.base_url, None, "project {:?}", project.name);
        assert_eq!(
            project.test_id_attribute, None,
            "project {:?}",
            project.name
        );
    }
    assert!(BrowserSetting::unknown().is_unknown());
    assert_eq!(
        BrowserSetting::Missing.resolve(Some(BrowserSetting::unknown()), Some("x".into())),
        None
    );
}
