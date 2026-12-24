use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::EdgeKind;
use crate::codebase::playwright_hooks::PlaywrightGraphScope;
use crate::codebase::playwright_hooks::PlaywrightSelectorEdgeInputs;
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::{discover_files, VisiblePathSnapshot};
use crate::playwright::config::test_support::load_settings;
use crate::playwright::graph::{
    collect_playwright_route_edges_from_snapshot, collect_playwright_selector_edges_with_graph,
};
use crate::playwright::playwright_config::parse::parse_from_path;
use crate::playwright::playwright_config::{load_selected, GraphProjects};
use no_mistakes_playwright::playwright_config::BrowserSetting;
use std::path::{Path, PathBuf};

fn overrides_fixture_root() -> PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/codebase-analysis/playwright-browser-setting-overrides/fixture",
        ),
    )
}

fn recovery_fixture_root() -> PathBuf {
    normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/codebase-analysis/playwright-browser-setting-overrides-recovery/fixture",
    ))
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
        imports: None,
        no_page_specs: false,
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
    )
    .edges;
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

#[test]
fn property_order_and_inline_browser_recovery_and_trace_spreads() {
    let root = recovery_fixture_root();
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));

    let groups_err = load_selected(
        &root,
        &["groups.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .err()
    .expect("trailing opaque spread after explicit key must not fall back to defaults.web");
    assert!(groups_err
        .to_string()
        .contains("cannot determine Playwright projects"));

    let overridden = load_selected(
        &root,
        &["groups-override.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(overridden.projects.len(), 1);
    assert_eq!(overridden.projects[0].name.as_deref(), Some("override-web"));
    assert_eq!(
        overridden.projects[0].base_url.as_deref(),
        Some("https://override.invalid")
    );

    let inline = load_selected(
        &root,
        &["inline-spread.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(inline.projects.len(), 2);
    assert_eq!(inline.projects[0].name.as_deref(), Some("web"));
    assert_eq!(
        inline.projects[0].base_url.as_deref(),
        Some("https://root.invalid")
    );
    assert_eq!(
        inline.projects[0].test_id_attribute.as_deref(),
        Some("data-root")
    );
    assert_eq!(inline.projects[1].name.as_deref(), Some("preserved"));
    assert_eq!(inline.projects[1].base_url, None);

    let trace_path = root.join("trace-conditional.config.ts");
    let trace_source = std::fs::read_to_string(&trace_path).unwrap();
    let standalone_trace = parse_from_path(&trace_source, &trace_path, &root).unwrap();
    let graph_trace = load_selected(
        &root,
        &["trace-conditional.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    for config in [&standalone_trace, &graph_trace] {
        let actual: Vec<_> = config
            .projects
            .iter()
            .map(|p| {
                (
                    p.name.as_deref().unwrap_or(""),
                    p.base_url.as_deref(),
                    p.test_id_attribute.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            actual,
            vec![
                (
                    "literal-with-trace",
                    Some("https://root.invalid"),
                    Some("data-qa"),
                ),
                (
                    "inherit-with-trace",
                    Some("https://root.invalid"),
                    Some("data-root"),
                ),
                (
                    "local-alias-trace",
                    Some("https://root.invalid"),
                    Some("data-root"),
                ),
            ]
        );
    }

    let root_trace_path = root.join("root-trace.config.ts");
    let root_trace_source = std::fs::read_to_string(&root_trace_path).unwrap();
    let standalone_root = parse_from_path(&root_trace_source, &root_trace_path, &root).unwrap();
    assert_eq!(
        standalone_root.projects[0].test_id_attribute.as_deref(),
        Some("data-root-qa")
    );
    let graph_root = load_selected(
        &root,
        &["root-trace.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(
        graph_root.projects[0].test_id_attribute.as_deref(),
        Some("data-root-qa")
    );

    let graph_accessors = load_selected(
        &root,
        &["accessors.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(graph_accessors.projects.len(), 4);
    for project in &graph_accessors.projects {
        assert_eq!(project.base_url, None, "project {:?}", project.name);
        assert_eq!(
            project.test_id_attribute, None,
            "project {:?}",
            project.name
        );
    }
}

#[test]
fn non_pure_or_key_bearing_conditional_spreads_remain_unknown() {
    let source = r#"
const cyc = { ...cyc };
const unsafeTest = hasCI() ? { trace: "on" } : {};
const unsafeAnd = hasCI() && { trace: "on" };
const badKey = process.env.CI ? { testIdAttribute: "data-ci" } : {};
const badVal = process.env.CI ? { trace: getTrace() } : {};
const dynObj = process.env.CI ? { [getKey()]: 1 } : {};
const badMethod = process.env.CI ? { trace() { return "on"; } } : {};
const okOps = !process.env.CI && typeof process.env.X === "string" ? { trace: "on" } : false;
export default {
  use: { baseURL: "https://root.invalid", testIdAttribute: "data-root" },
  projects: [
    { name: "ok-ops", testDir: "e2e", use: { ...okOps, ...cyc } },
    { name: "unsafe-test", testDir: "e2e", use: { ...unsafeTest } },
    { name: "unsafe-and", testDir: "e2e", use: { ...unsafeAnd } },
    { name: "bad-key", testDir: "e2e", use: { ...badKey } },
    { name: "bad-val", testDir: "e2e", use: { ...badVal } },
    { name: "dyn-obj", testDir: "e2e", use: { ...dynObj } },
    { name: "bad-method", testDir: "e2e", use: { ...badMethod } },
  ],
};
"#;
    let parsed = parse_from_path(
        source,
        Path::new("playwright.config.ts"),
        Path::new("/repo"),
    )
    .unwrap();
    let results: Vec<_> = parsed
        .projects
        .iter()
        .map(|p| {
            (
                p.name.as_deref().unwrap_or(""),
                p.test_id_attribute.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        results,
        vec![
            ("ok-ops", None),
            ("unsafe-test", None),
            ("unsafe-and", None),
            ("bad-key", None),
            ("bad-val", None),
            ("dyn-obj", None),
            ("bad-method", None),
        ]
    );
}

#[test]
fn read_browser_settings_reads_direct_and_nested_use_overrides() {
    let (src, alloc) = (
        "const cfg = { use: { baseURL: 'https://a.invalid' }, testIdAttribute: 'data-pw' };",
        oxc_allocator::Allocator::default(),
    );
    let parsed = oxc_parser::Parser::new(&alloc, src, oxc_span::SourceType::ts()).parse();
    let Some(oxc_ast::ast::Statement::VariableDeclaration(decl)) = parsed.program.body.first()
    else {
        panic!("expected declaration");
    };
    let Some(oxc_ast::ast::Expression::ObjectExpression(obj)) = decl.declarations[0].init.as_ref()
    else {
        panic!("expected object");
    };
    let (base, id) = crate::playwright::playwright_config::read_browser_settings(
        obj,
        src,
        &Default::default(),
        &Default::default(),
    );
    assert!(matches!(base, BrowserSetting::Override(Some(v)) if v == "https://a.invalid"));
    assert!(matches!(id, BrowserSetting::Override(Some(v)) if v == "data-pw"));

    let (root, tsconfig) = (recovery_fixture_root(), TsConfig::default());
    let store = VisiblePathSnapshot::new(&root).source_store_for(&root);
    let graph = GraphProjects::new(&tsconfig, store);
    let srcs = Some(&*graph.sources);
    let cases: [(&str, &[Option<&str>]); 5] = [
        ("reassigned-project-use.config.ts", &[None, None]),
        ("logged-alias-factory.config.ts", &[Some("data-pw"), None]),
        (
            "shadowed-logged-alias-factory.config.ts",
            &[Some("data-pw")],
        ),
        ("shadowed-module-use-factory.config.ts", &[Some("data-pw")]),
        (
            "imported-shadowing-local-use.config.ts",
            &[Some("data-pw"), None, None],
        ),
    ];
    for (file, want) in cases {
        let cfg = load_selected(&root, &[file.into()], None, srcs, Some(&graph)).unwrap();
        let got: Vec<_> = cfg
            .projects
            .iter()
            .map(|p| p.test_id_attribute.as_deref())
            .collect();
        assert_eq!(got.as_slice(), want, "{file}");
    }
}
