use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::playwright_config::parse::parse_from_path;
use crate::playwright::playwright_config::{load_selected, GraphProjects};
use no_mistakes_playwright::playwright_config::{BrowserSetting, TestProject};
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

    let (r_url, r_id) = (Some("https://restored.invalid"), Some("data-restored"));
    let (root_url, root_id) = (Some("https://root.invalid"), Some("data-root"));
    let expected = [
        ("opaque-before", r_url, r_id),
        ("opaque-after", None, None),
        ("top-level-opaque-after", None, None),
        ("getter-after-spread", None, None),
        ("restored-later", r_url, r_id),
        ("helper-not-evaluated", None, None),
        ("helper-spread-not-evaluated", None, None),
        ("conditional-foreign-keys", root_url, root_id),
        ("conditional-project-keys", root_url, root_id),
        ("root-inherited", root_url, root_id),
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
    let unread = BrowserSetting::Override(None);
    assert!(unread.is_unknown());
    let resolved = BrowserSetting::Missing.resolve(Some(unread), Some("x".into()));
    assert_eq!(resolved, None);
}

#[test]
fn both_readers_report_the_line_that_makes_a_setting_unreadable() {
    let root = recovery_fixture_root();
    let path = root.join("unread-positions.config.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let standalone = parse_from_path(&source, &path, &root).unwrap();
    let tsconfig = TsConfig::default();
    let store = VisiblePathSnapshot::new(&root).source_store_for(&root);
    let graph = GraphProjects::new(&tsconfig, store);
    let file = "unread-positions.config.ts".into();
    let resolved = load_selected(&root, &[file], None, Some(&graph.sources), Some(&graph));

    for projects in [&standalone.projects, &resolved.unwrap().projects] {
        let lines: Vec<_> = projects
            .iter()
            .map(|project| {
                let unread = project.unreadable_browser_settings.iter();
                let lines: Vec<_> = unread.map(|reading| (reading.key, reading.line)).collect();
                (project.name.as_deref().unwrap(), lines)
            })
            .collect();
        let both = |url, id| vec![("baseURL", url), ("testIdAttribute", id)];
        assert_eq!(
            lines,
            [
                ("value", both(12, 13)),
                ("spread", both(21, 21)),
                ("only-spread", both(28, 28)),
                ("spread-in-local-object", both(3, 3)),
                ("method", both(42, 45)),
                ("computed-key", both(55, 55)),
                ("local-names", both(60, 60)),
                ("direct-local-names", both(64, 65)),
                ("local-use", both(76, 76)),
            ]
        );
    }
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
fn settings_that_the_graph_reader_resolves_are_no_longer_unread() {
    let root = recovery_fixture_root();
    let path = root.join("inline-spread.config.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let standalone = parse_from_path(&source, &path, &root).unwrap();
    let tsconfig = TsConfig::default();
    let store = VisiblePathSnapshot::new(&root).source_store_for(&root);
    let graph = GraphProjects::new(&tsconfig, store);
    let file = "inline-spread.config.ts".into();
    let resolved = load_selected(&root, &[file], None, Some(&graph.sources), Some(&graph));

    let unread = |projects: &[TestProject]| -> Vec<(String, Vec<&str>)> {
        projects
            .iter()
            .map(|project| {
                let keys = project.unreadable_browser_settings.iter();
                let name = project.name.clone().unwrap();
                (name, keys.map(|reading| reading.key).collect())
            })
            .collect()
    };
    let both = vec!["baseURL", "testIdAttribute"];
    assert_eq!(
        unread(&standalone.projects),
        [
            ("web".to_string(), both.clone()),
            ("preserved".to_string(), both.clone())
        ]
    );
    assert_eq!(
        unread(&resolved.unwrap().projects),
        [("web".to_string(), vec![]), ("preserved".to_string(), both)]
    );
}

#[test]
fn both_readers_keep_the_urls_that_an_unread_base_url_spells_out() {
    let root = recovery_fixture_root();
    let path = root.join("written-urls.config.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let standalone = parse_from_path(&source, &path, &root).unwrap();
    let tsconfig = TsConfig::default();
    let store = VisiblePathSnapshot::new(&root).source_store_for(&root);
    let graph = GraphProjects::new(&tsconfig, store);
    let file = "written-urls.config.ts".into();
    let resolved = load_selected(&root, &[file], None, Some(&graph.sources), Some(&graph));

    let urls = |vs: &[&str]| vs.iter().map(|v| v.to_string()).collect::<Vec<_>>();
    let shop = "https://shop.example.com";
    for projects in [&standalone.projects, &resolved.unwrap().projects] {
        let written: Vec<_> = projects
            .iter()
            .map(|project| {
                let mut unread = project.unreadable_browser_settings.iter();
                let base_url = unread.find(|reading| reading.key == "baseURL").unwrap();
                (
                    project.name.as_deref().unwrap(),
                    base_url.written_urls.clone(),
                )
            })
            .collect();
        assert_eq!(
            written,
            [
                ("prior-use", urls(&["http://web:4000", shop])),
                ("prior-direct", urls(&["http://web:4000", shop])),
                ("prior-unknown", urls(&["http://web:4000", shop])),
                ("fallback", urls(&[shop])),
                ("template", urls(&[shop])),
                ("local-names", urls(&["http://web:4000"])),
                (
                    "whole-use",
                    urls(&["http://localhost:3000", "https://staging.example.com"])
                ),
                ("helper", urls(&[shop])),
                ("direct", urls(&[shop])),
                ("other-setting", urls(&[shop])),
                ("hidden-literal", urls(&[shop])),
                ("method", urls(&[shop])),
                ("local-use", urls(&["http://web:4000", shop])),
                ("path-in-template", urls(&[shop])),
                ("host-in-template", urls(&[])),
                ("nothing-written", urls(&[])),
                ("spread-whole-use", urls(&["https://ci-spread.example.com"])),
                (
                    "spread-direct",
                    urls(&["https://direct-spread.example.com"])
                ),
                ("spread-use-aliased", urls(&[shop])),
                (
                    "spread-direct-nonpure",
                    urls(&["https://direct-ci.example.com"])
                ),
                (
                    "spread-two-uses",
                    urls(&["https://ci-one.example.com", "https://ci-two.example.com"])
                ),
            ]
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
            // A value cannot add a key: `trace` is foreign to the browser
            // settings, however opaque `getTrace()` is, so the root shows.
            ("bad-val", Some("data-root")),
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
        Path::new("playwright.config.ts"),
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
