use super::{parse_program_with_resolver, ParsedPlaywrightConfig};

use crate::codebase::ts_resolver::{ImportResolver, TsConfig};
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::Path;

pub(in crate::integration_tests) fn parse_program(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    config_dir: &Path,
    tsconfig: &TsConfig,
    visible_files: Option<&crate::fx::PathSet>,
) -> Result<ParsedPlaywrightConfig> {
    let resolver = match visible_files {
        Some(visible) => ImportResolver::new(tsconfig).with_visible(visible),
        None => ImportResolver::new(tsconfig),
    };
    parse_program_with_resolver(
        program,
        source,
        path,
        config_dir,
        &resolver,
        crate::integration_tests::project_config::DirectoryPolicy::Strict,
    )
}

impl ParsedPlaywrightConfig {
    pub(in crate::integration_tests) fn into_projects(
        self,
        root: &Path,
        config: &str,
    ) -> Vec<crate::integration_tests::types::ConfigProject> {
        self.into_projects_from_visible(root, config, None)
            .expect("regex projection requires the caller-owned visible inventory")
    }
}

#[test]
fn playwright_imported_default_records_the_selection_failure() {
    use crate::integration_tests::{
        prepare_runner_configs, runner_config::take_unresolved_projects,
    };
    use crate::playwright::test_support::fixture_path;
    let root = fixture_path(&["codebase-analysis", "playwright-mixed-projects"]);
    let path = root.join("missing.config.ts");
    let source = crate::playwright::test_support::fixture_source(&[
        "codebase-analysis",
        "playwright-mixed-projects",
        "missing.config.ts",
    ]);
    let tsconfig = TsConfig::default();
    let configs = prepare_runner_configs(
        &root,
        &Default::default(),
        std::slice::from_ref(&path),
        &tsconfig,
    );
    let (issues, _) = configs.with_request_cache(None, || {
        crate::ast::with_program(&path, &source, |program, source| {
            let parsed = parse_program(program, source, &path, &root, &tsconfig, None).unwrap();
            assert!(parsed.projects.is_empty());
        })
        .unwrap();
        take_unresolved_projects()
    });
    assert_eq!(
        issues,
        [
            crate::codebase::playwright_hooks::UnresolvedPlaywrightProject {
                path,
                line: 2,
                cause: crate::codebase::playwright_hooks::UnresolvedPlaywrightCause::Import,
            }
        ]
    );
}

#[test]
fn computed_accessors_preserve_uncertainty_for_root_and_project_directories() {
    use crate::codebase::playwright_hooks::UnresolvedPlaywrightCause;
    use crate::integration_tests::{
        prepare_runner_configs, runner_config::take_unresolved_projects,
    };
    use crate::playwright::test_support::fixture_path;

    let root = fixture_path(&["check-runner", "playwright-computed-accessors"]);
    let tsconfig = TsConfig::default();

    for (file, expected_scopes, expected_cause) in [
        (
            "project-computed.config.ts",
            vec!["sibling"],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        (
            "project-computed-override.config.ts",
            vec!["sibling"],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        ("project-computed-settled.config.ts", vec!["settled"], None),
        (
            "root-computed-inherited.config.ts",
            vec!["sibling"],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        (
            "root-computed-all-explicit.config.ts",
            vec!["sibling"],
            None,
        ),
        ("root-computed-settled.config.ts", vec!["settled"], None),
        (
            "root-computed-empty.config.ts",
            vec![],
            Some(UnresolvedPlaywrightCause::Directory),
        ),
        (
            "root-computed-default.config.ts",
            vec![],
            Some(UnresolvedPlaywrightCause::RootComputedKey),
        ),
    ] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let configs = prepare_runner_configs(
            &root,
            &Default::default(),
            std::slice::from_ref(&path),
            &tsconfig,
        );
        let first = std::cell::OnceCell::new();
        let ((issues, projects), _) = configs.with_request_cache(None, || {
            let parsed = crate::ast::with_program(&path, &source, |program, source| {
                parse_program_with_resolver(
                    program,
                    source,
                    &path,
                    &root,
                    &ImportResolver::new(&tsconfig),
                    crate::integration_tests::project_config::DirectoryPolicy::KnownOnly(&first),
                )
                .unwrap()
            })
            .unwrap();
            (
                take_unresolved_projects(),
                parsed.into_projects(&root, file),
            )
        });
        assert!(first.get().is_none(), "{file}: {:?}", first.get());
        assert!(!projects.is_empty(), "{file}: expected non-empty projects");
        for project in &projects {
            assert_eq!(
                project.directory_fallback.is_some(),
                project.scope.is_none(),
                "{file}: {:?}",
                project.policy_name
            );
        }
        for project in projects.iter().filter(|project| project.scope.is_none()) {
            assert!(project.include.is_empty(), "{file}: {:?}", project.include);
            assert!(project.exclude.is_empty(), "{file}: {:?}", project.exclude);
            assert!(
                project.matcher_warnings.is_empty(),
                "{file}: {:?}",
                project.matcher_warnings
            );
            assert_eq!(project.config.as_deref(), Some(file));
        }
        if file == "project-computed.config.ts" {
            let unknown = projects
                .iter()
                .find(|project| project.scope.is_none())
                .expect("unknown project shell");
            assert_eq!(unknown.policy_name.as_deref(), Some("computed"));
            assert_eq!(unknown.runner_project_arg.as_deref(), Some("computed"));
        }
        let scopes: Vec<_> = projects
            .iter()
            .filter_map(|project| project.scope.as_deref())
            .collect();
        assert_eq!(scopes, expected_scopes, "{file}");
        let actual_cause = issues.first().map(|issue| issue.cause);
        assert_eq!(actual_cause, expected_cause, "{file}: {issues:?}");
    }
}

fn direct_compat_fixture_root() -> std::path::PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-direct-compat-fallback/fixture"),
    )
}

#[test]
fn non_string_direct_compat_fields_inherit_root_while_runtime_expressions_do_not() {
    use super::BrowserSetting;
    use crate::playwright::playwright_config::{load_selected, GraphProjects};
    let root = direct_compat_fixture_root();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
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
    use crate::playwright::playwright_config::{load_selected, GraphProjects};
    let root = direct_compat_fixture_root();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let load = |file: &str| {
        load_selected(
            &root,
            &[file.into()],
            None,
            Some(&graph.sources),
            Some(&graph),
        )
    };
    let reassigned = load("reassigned.config.ts").unwrap();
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

    let imported = load("imported-read-only-primitive.config.ts").unwrap();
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

    let mutated_factory = load("imported-factory-mutated-use.config.ts").unwrap();
    assert_eq!(mutated_factory.projects.len(), 1);
    assert_eq!(
        mutated_factory.projects[0].name.as_deref(),
        Some("mutated-use-factory")
    );
    assert_eq!(mutated_factory.projects[0].base_url, None);
}

#[test]
fn non_string_direct_compat_fields_attribute_routes_and_selectors_correctly() {
    use crate::codebase::analysis_session::PathInterner;
    use crate::codebase::dependencies::graph::EdgeKind;
    use crate::codebase::playwright_hooks::{PlaywrightGraphScope, PlaywrightSelectorEdgeInputs};
    use crate::codebase::ts_source::{discover_files, VisiblePathSnapshot};
    use crate::playwright::config::test_support::load_settings;
    use crate::playwright::graph::{
        collect_playwright_route_edges_from_snapshot, collect_playwright_selector_edges_with_graph,
    };
    let root = direct_compat_fixture_root();
    let all_files = discover_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &all_files);
    let tsconfig = TsConfig::default();
    let settings = load_settings(&root, None, &[], None).unwrap();
    let interner = PathInterner::new();
    let scope = PlaywrightGraphScope {
        settings: std::slice::from_ref(&settings),
        ..Default::default()
    };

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
    let browser_setting_uses = std::sync::Mutex::new(Vec::new());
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
            browser_setting_uses: &browser_setting_uses,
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

#[test]
fn selection_spreads_keep_proved_literals_and_reject_opaque_overrides() {
    use crate::playwright::playwright_config::{load_selected, GraphProjects, UnresolvedProjects};
    let root = crate::playwright::test_support::fixture_path(&[
        "codebase-analysis",
        "playwright-selection-spreads",
    ]);
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let load = |file: &str| {
        load_selected(
            &root,
            &[file.into()],
            None,
            Some(&graph.sources),
            Some(&graph),
        )
    };
    for file in [
        "safe-conditional.config.ts",
        "safe-null.config.ts",
        "safe-method.config.ts",
    ] {
        let config = load(file).unwrap();
        assert_eq!(config.projects.len(), 1, "{file}");
        assert_eq!(config.projects[0].name.as_deref(), Some("kept"), "{file}");
        assert_eq!(config.projects[0].test_dir, "kept", "{file}");
    }
    for file in [
        "getter-spread.config.ts",
        "selection-key.config.ts",
        "non-static-test.config.ts",
        "logical-or.config.ts",
        "spread-binding.config.ts",
        "shadowed-undefined.config.ts",
    ] {
        let err = load(file).err().expect(file);
        assert!(err.is::<UnresolvedProjects>(), "{file}: {err}");
    }
}
