use super::collect_playwright_selector_edges_with_graph;
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::{Edge, EdgeKind};
use crate::codebase::playwright_hooks::PlaywrightGraphScope;
use crate::codebase::playwright_hooks::PlaywrightSelectorEdgeInputs;
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::{discover_files, VisiblePathSnapshot};
use crate::playwright::config::test_support::load_settings;
use crate::playwright::graph::collect_playwright_route_edges_from_snapshot;
use no_mistakes_playwright::analysis::browser_setting_warnings::{
    one_per_config_line, BrowserSettingUse,
};
use std::path::{Path, PathBuf};

const OBSCURED_SPECS: [&str; 5] = [
    "e2e/getter-after-spread/route.spec.ts",
    "e2e/helper-spread/route.spec.ts",
    "e2e/helper/route.spec.ts",
    "e2e/opaque-after/route.spec.ts",
    "e2e/top-level-opaque-after/route.spec.ts",
];

fn overrides_fixture_root() -> PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/playwright-browser-setting-overrides/fixture",
        ),
    )
}

struct Collected {
    routes: Vec<Edge>,
    selectors: Vec<Edge>,
    uses: Vec<BrowserSettingUse>,
}

fn collect(root: &Path) -> Collected {
    let all_files = discover_files(root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(root, &all_files);
    let tsconfig = TsConfig::default();
    let settings = load_settings(root, None, &[], None).unwrap();
    let interner = PathInterner::new();
    let scope = PlaywrightGraphScope {
        settings: std::slice::from_ref(&settings),
        ..Default::default()
    };

    let app_routes = crate::playwright::analysis::pipeline_routes::shared_playwright_routes(
        root, &settings, None, &snapshot,
    );
    assert!(!app_routes.is_empty(), "expected /orders route under app/");
    let (discovered, _) = crate::playwright::analysis::pipeline_setup::discover_graph_tests(
        root,
        &settings,
        None,
        &snapshot,
        Some((&tsconfig, None, None)),
    )
    .unwrap();
    assert_eq!(discovered.len(), 10);

    let routes = collect_playwright_route_edges_from_snapshot(
        root,
        None,
        &all_files,
        None,
        (&snapshot, &tsconfig, None),
        scope,
        &interner,
    )
    .edges;
    let browser_setting_uses = std::sync::Mutex::new(Vec::new());
    let selectors = collect_playwright_selector_edges_with_graph(
        root,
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
            browser_setting_uses: &browser_setting_uses,
        },
    )
    .unwrap();
    Collected {
        routes,
        selectors,
        uses: browser_setting_uses.into_inner().unwrap(),
    }
}

#[test]
fn obscured_projects_lose_route_and_selector_attribution_without_evaluating_helpers() {
    let root = overrides_fixture_root();
    let Collected {
        routes: route_edges,
        selectors: selector_edges,
        ..
    } = collect(&root);

    let route_paths = |edges: &[Edge]| {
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
        route_paths(&route_edges),
        vec![
            "e2e/conditional-foreign-keys/route.spec.ts".to_string(),
            "e2e/conditional-project-keys/route.spec.ts".to_string(),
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
    for spec in [
        "e2e/conditional-foreign-keys/route.spec.ts",
        "e2e/conditional-project-keys/route.spec.ts",
    ] {
        assert_eq!(
            targets_for(spec),
            vec!["app/components/RootBtn.tsx"],
            "a conditional spread whose static keys are foreign must not hide the root settings: {spec}"
        );
    }
    for obscured_spec in OBSCURED_SPECS {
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
fn only_the_specs_of_obscured_projects_report_a_lost_base_url() {
    // Every `getByTestId` call matches a configured attribute, so none is lost.
    let uses = collect(&overrides_fixture_root()).uses;
    let warnings = one_per_config_line(uses);
    let mut reported: Vec<_> = warnings
        .iter()
        .flat_map(|warning| {
            let specs = std::iter::once(&warning.test_file).chain(&warning.other_specs);
            specs.map(|spec| (warning.key, spec.as_str()))
        })
        .collect();
    reported.sort_unstable();
    reported.dedup();
    assert_eq!(reported, OBSCURED_SPECS.map(|spec| ("baseURL", spec)));
}

#[test]
fn empty_playwright_discovery_skips_app_selector_reads() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/no-playwright-selector-scan/fixture"),
    );
    let all_files = discover_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &all_files);
    let tsconfig = TsConfig::default();
    let settings = load_settings(&root, None, &[], None).unwrap();
    let interner = PathInterner::new();
    let scope = PlaywrightGraphScope {
        settings: std::slice::from_ref(&settings),
        ..Default::default()
    };
    let browser_setting_uses = std::sync::Mutex::new(Vec::new());

    let edges = collect_playwright_selector_edges_with_graph(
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
            browser_setting_uses: &browser_setting_uses,
        },
    )
    .unwrap();

    assert!(edges.is_empty());
    assert_eq!(snapshot.source_store_for(&root).physical_read_count(), 0);
}
