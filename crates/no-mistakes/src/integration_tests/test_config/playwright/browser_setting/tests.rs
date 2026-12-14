use super::BrowserSetting;
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::EdgeKind;
use crate::codebase::playwright_hooks::{PlaywrightGraphScope, PlaywrightSelectorEdgeInputs};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::{discover_files, VisiblePathSnapshot};
use crate::playwright::config::test_support::load_settings;
use crate::playwright::graph::{
    collect_playwright_route_edges_from_snapshot, collect_playwright_selector_edges_with_graph,
};
use crate::playwright::playwright_config::{load_selected, GraphProjects};
use std::path::Path;

fn fixture_root() -> std::path::PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-direct-compat-fallback/fixture"),
    )
}

#[test]
fn non_string_direct_compat_fields_inherit_root_while_runtime_expressions_do_not() {
    let root = fixture_root();
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));

    let inline_parsed =
        load_selected(&root, &["inline.config.ts".into()], None, None, None).unwrap();
    let recovered = load_selected(
        &root,
        &["playwright.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    let recovered_inline = load_selected(
        &root,
        &["inline.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();

    let expected = [
        (
            "non-string-number",
            Some("https://root.invalid"),
            Some("data-root"),
        ),
        (
            "non-string-null-unary",
            Some("https://root.invalid"),
            Some("data-root"),
        ),
        ("opaque-runtime-expr", None, None),
        (
            "non-string-with-use-override",
            Some("https://nested.invalid"),
            Some("data-nested"),
        ),
        ("string-with-opaque-use", None, None),
        ("nested-non-string-use", None, None),
    ];

    for projects in [
        &inline_parsed.projects,
        &recovered.projects,
        &recovered_inline.projects,
    ] {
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

    assert_eq!(
        BrowserSetting::Inherit.resolve(None, Some("https://root.invalid".into())),
        Some("https://root.invalid".into())
    );
}

#[test]
fn reassigned_direct_compat_binding_stays_unknown_instead_of_inheriting_root() {
    let root = fixture_root();
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let reassigned = load_selected(
        &root,
        &["reassigned.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(reassigned.projects.len(), 2);
    assert_eq!(
        reassigned.projects[0].name.as_deref(),
        Some("reassigned-compat")
    );
    assert_eq!(reassigned.projects[0].base_url, None);
    assert_eq!(
        reassigned.projects[0].test_id_attribute.as_deref(),
        Some("data-root")
    );
    assert_eq!(
        reassigned.projects[1].name.as_deref(),
        Some("reassigned-use")
    );
    assert_eq!(reassigned.projects[1].base_url, None);
    assert_eq!(
        reassigned.projects[1].test_id_attribute.as_deref(),
        Some("data-root")
    );

    let imported = load_selected(
        &root,
        &["imported-read-only-primitive.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(imported.projects.len(), 2);
    assert_eq!(
        imported.projects[0].name.as_deref(),
        Some("imported-read-only-primitive")
    );
    assert_eq!(
        imported.projects[0].base_url.as_deref(),
        Some("https://app.example")
    );
    assert_eq!(
        imported.projects[1].name.as_deref(),
        Some("imported-reassigned-primitive")
    );
    assert_eq!(imported.projects[1].base_url, None);

    let mutated_factory = load_selected(
        &root,
        &["imported-factory-mutated-use.config.ts".into()],
        None,
        Some(&*graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(mutated_factory.projects.len(), 1);
    assert_eq!(
        mutated_factory.projects[0].name.as_deref(),
        Some("mutated-use-factory")
    );
    assert_eq!(mutated_factory.projects[0].base_url, None);
}

#[test]
fn non_string_direct_compat_fields_attribute_routes_and_selectors_correctly() {
    let root = fixture_root();
    let all_files = discover_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &all_files);
    let tsconfig = TsConfig::default();
    let settings = load_settings(&root, None, &[], None).unwrap();
    let interner = PathInterner::new();
    let scope = PlaywrightGraphScope {
        settings: std::slice::from_ref(&settings),
        unresolved: None,
    };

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

    let mut routed_specs: Vec<String> = route_edges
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
    routed_specs.sort();
    routed_specs.dedup();
    assert_eq!(
        routed_specs,
        vec![
            "e2e/non-string-null-unary/route.spec.ts",
            "e2e/non-string-number/route.spec.ts",
            "e2e/non-string-with-use-override/route.spec.ts",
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
        targets_for("e2e/non-string-number/route.spec.ts"),
        vec!["app/components/RootBtn.tsx"]
    );
    assert_eq!(
        targets_for("e2e/non-string-null-unary/route.spec.ts"),
        vec!["app/components/RootBtn.tsx"]
    );
    assert_eq!(
        targets_for("e2e/non-string-with-use-override/route.spec.ts"),
        vec!["app/components/NestedBtn.tsx"]
    );
    for unknown_spec in [
        "e2e/opaque-runtime-expr/route.spec.ts",
        "e2e/string-with-opaque-use/route.spec.ts",
        "e2e/nested-non-string-use/route.spec.ts",
    ] {
        assert_eq!(
            targets_for(unknown_spec),
            vec![
                "app/components/DirectBtn.tsx",
                "app/components/FallbackBtn.tsx",
                "app/components/NestedBtn.tsx",
                "app/components/RootBtn.tsx",
            ]
        );
    }
}
