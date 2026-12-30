use super::config::{self, Invocation, Options, Target, Traversal, UnknownCalls};
use super::*;
use no_mistakes_core::codebase::rules::run_check;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

mod support;
pub(super) use support::{expand_roots, finding_for_site};

pub(super) fn options(yaml: &str) -> Options {
    serde_yaml::from_str(yaml).unwrap()
}

fn application(name: &str, yaml: &str) -> RuleDef {
    RuleDef {
        name: Some(name.to_string()),
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    }
}

pub(super) fn call_graph() -> (
    PathBuf,
    no_mistakes_core::codebase::dependencies::graph::DepGraph,
) {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/call-traversal/fixture"),
    );
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &tsconfig,
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan {
            calls: true,
            imports: true,
            ..Default::default()
        },
    )
    .unwrap();
    (root, graph)
}

fn coverage_root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-calls/coverage/fixture"),
    )
}

pub(super) fn forbidden_calls_case(name: &str) -> PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("forbidden-calls")
        .join(format!("cases/{name}.yml"))
}

fn coverage_findings(
    case: &str,
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    run_check(&coverage_root(), Some(&forbidden_calls_case(case)), None)
}

mod config_validation;

#[test]
fn graph_plan_requests_calls_for_repeated_applications() {
    crate::tests::ensure_installed();
    let config = NoMistakesConfig {
        rules: vec![
            application(
                "first",
                "roots: [{ file: src/entry.mts }]\ntargets: [{ exact: diamondLeft }]",
            ),
            application(
                "second",
                "roots: [{ file: src/entry.mts }]\ntargets: [{ terminal: diamondLeft }]",
            ),
        ],
        ..Default::default()
    };
    assert!(graph_plan(&config).is_some());
}

#[test]
fn applications_are_ordered_and_overlap_independently() {
    crate::tests::ensure_installed();
    let (root, graph) = call_graph();
    let config = NoMistakesConfig {
        rules: vec![
            application("exact", "roots: [{ function: { file: src/entry.mts, symbol: entry } }]\ntargets: [{ exact: diamondLeft }]"),
            application("terminal", "roots: [{ function: { file: src/entry.mts, symbol: entry } }]\ntargets: [{ terminal: diamondLeft }]"),
        ],
        ..Default::default()
    };
    let files = vec![root.join("src/entry.mts")];
    let findings = check_with_graph(&root, &config, &graph, None, None, &files, None)
        .unwrap()
        .findings;
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert!(findings[0].message.contains("(exact, application #1)"));
    assert!(findings[1].message.contains("(terminal, application #2)"));
}

#[test]
fn traversal_and_invocation_options_deserialize_exactly() {
    crate::tests::ensure_installed();
    let direct = options(
        "roots: [{ file: src/entry.mts }]\ntraversal: direct\ntargets: [{ exact: diamondLeft }]",
    );
    assert!(matches!(direct.traversal, Traversal::Direct));
    let file = options("roots: [{ module: src/entry.mts }]\ntraversal: file\nmaxDepth: 4\ninvocations: [construct]\ntargets: [{ terminal: Widget }]");
    assert!(matches!(file.traversal, Traversal::File));
    assert_eq!(file.max_depth, Some(4));
    assert!(matches!(
        file.invocations.as_slice(),
        [Invocation::Construct]
    ));
    let transitive =
        options("roots: [{ vitest: [unit] }]\ntraversal: transitive\nunknownCalls: finding");
    assert!(matches!(transitive.traversal, Traversal::Transitive));
    assert_eq!(transitive.unknown_calls, UnknownCalls::Finding);
}

#[test]
fn selector_variants_deserialize_without_textual_fallbacks() {
    crate::tests::ensure_installed();
    let opts = options("roots: [{ file: src/entry.mts }]\ntargets:\n  - global: setTimeout\n  - exact: timers.setTimeout\n  - terminal: setTimeout\n  - moduleExport: { module: node:timers/promises, export: setTimeout }\n  - function: { file: src/timers.mts, symbol: sleep }");
    assert_eq!(opts.targets.len(), 5);
    assert!(matches!(opts.targets[0], Target::Global(_)));
    assert!(matches!(opts.targets[1], Target::Exact(_)));
    assert!(matches!(opts.targets[2], Target::Terminal(_)));
    assert!(matches!(opts.targets[3], Target::ModuleExport(_)));
    assert!(matches!(opts.targets[4], Target::Function(_)));
}

#[test]
fn function_and_terminal_selectors_use_canonical_repository_targets() {
    crate::tests::ensure_installed();
    use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
    use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, ResolvedCallTarget};

    let root = coverage_root();
    let app = application(
        "canonical",
        "roots: [{ file: src/selectors.mts }]\ntargets: [{ function: { file: src/targets.mts, symbol: repositoryTarget } }]",
    );
    let opts = options(
        "roots: [{ file: src/selectors.mts }]\ntargets: [{ function: { file: src/targets.mts, symbol: repositoryTarget } }]",
    );
    let repository_site = ResolvedCallSite {
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node: None,
        file: root.join("src/selectors.mts"),
        caller: Some("selectorCalls".to_string()),
        caller_id: None,
        line: 8,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "repositoryTarget".to_string(),
        target: ResolvedCallTarget::RepositoryFunction {
            file: root.join("src/targets.mts"),
            scope: "repositoryTarget".to_string(),
        },
    };
    assert_eq!(
        finding_for_site(
            &root,
            &app,
            "canonical, application #1",
            &opts,
            &repository_site
        )
        .expect("canonical repository target matches")
        .target
        .as_deref(),
        Some("repository function `src/targets.mts#repositoryTarget`")
    );

    let terminal =
        options("roots: [{ file: src/selectors.mts }]\ntargets: [{ terminal: repositoryTarget }]");
    assert_eq!(
        finding_for_site(
            &root,
            &app,
            "canonical, application #1",
            &terminal,
            &repository_site
        )
        .expect("terminal selector matches repository scope")
        .target
        .as_deref(),
        Some("terminal `repositoryTarget`")
    );
}

#[test]
fn vitest_roots_require_a_catalog_and_absolute_function_roots_resolve() {
    crate::tests::ensure_installed();
    let (root, graph) = call_graph();
    let files = vec![root.join("src/entry.mts")];
    let vitest = options("roots: [{ vitest: true }]\ntargets: [{ global: setTimeout }]");
    let error = expand_roots(&root, &vitest, &graph, &files).unwrap_err();
    assert!(error
        .to_string()
        .contains("require a prepared Vitest project catalog"));

    let entry = root.join("src/entry.mts");
    let function = options(&format!(
        "roots: [{{ function: {{ file: {}, symbol: entry }} }}]\ntargets: [{{ global: setTimeout }}]",
        entry.display()
    ));
    let nodes = expand_roots(&root, &function, &graph, &files)
        .expect("absolute function roots resolve from the configured file");
    assert!(!nodes.is_empty());
}
#[test]
fn module_root_without_callable_source_is_rejected() {
    crate::tests::ensure_installed();
    let error = coverage_findings("module-without-callable-source")
        .expect_err("a module without callable sources must be rejected");
    assert!(
        error
            .to_string()
            .contains("configured root resolves to no callable source"),
        "{error:#}"
    );
}

#[test]
fn prepared_vitest_catalog_handles_unconfigured_and_unknown_projects() {
    crate::tests::ensure_installed();
    let root = coverage_root();
    let visible = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let snapshot =
        no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &visible);
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let tsconfig_catalog =
        no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::forced(&root, tsconfig, None);

    let unconfigured: NoMistakesConfig = serde_yaml::from_str(
        "tests:\n  vitest:\n    configs: missing.config.ts\n    projects:\n      unit:\n        include: [src/**/*.test.mts]",
    )
    .unwrap();
    let empty = no_mistakes_core::codebase::rules::prepare_vitest_project_catalog(
        &root,
        &unconfigured,
        &snapshot,
        &tsconfig_catalog,
    );
    assert!(empty.config_projects().unwrap().is_empty());

    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let catalog = no_mistakes_core::codebase::rules::prepare_vitest_project_catalog(
        &root,
        &config,
        &snapshot,
        &tsconfig_catalog,
    );
    let error = catalog
        .matching_files(&root, &["missing".to_string()], &visible)
        .unwrap_err();
    assert!(error.to_string().contains("names an unknown project"));
}

#[test]
fn malformed_selector_configuration_fails_through_the_public_runner() {
    crate::tests::ensure_installed();
    let error = coverage_findings("malformed-module-export").unwrap_err();

    assert!(error.to_string().contains("invalid options"), "{error:#}");
}

#[test]
fn ambiguous_selector_maps_are_rejected() {
    crate::tests::ensure_installed();
    let error = coverage_findings("ambiguous-selector-map").unwrap_err();

    assert!(error.to_string().contains("invalid options"), "{error:#}");
}
#[test]
fn missing_file_root_is_rejected() {
    crate::tests::ensure_installed();
    let error = coverage_findings("missing-file-root").unwrap_err();

    assert!(error
        .to_string()
        .contains("file root `missing.mts` is not a file"));
}
#[test]
fn invalid_configuration_is_not_suppressed() {
    crate::tests::ensure_installed();
    let invalid = coverage_findings("missing-roots");

    assert!(
        invalid.is_err(),
        "invalid configuration must not be suppressed"
    );
}

#[test]
fn shared_expand_roots_supports_exclude_roots_and_rejects_invalid_roots() {
    crate::tests::ensure_installed();
    let (root, graph) = call_graph();
    let files = vec![root.join("src/entry.mts")];
    let exclude_all =
        no_mistakes_core::config::v2::schema::StringOrList::One("src/entry.mts".to_string());
    let valid_roots: serde_yaml::Value = serde_yaml::from_str("[{ file: src/entry.mts }]").unwrap();
    let excluded_err = no_mistakes_core::codebase::rules::call_policy::expand_roots(
        no_mistakes_core::codebase::rules::call_policy::SharedRoots {
            rule: RULE_ID,
            root: &root,
            roots: Some(&valid_roots),
            exclude_roots: Some(&exclude_all),
            graph: &graph,
            vitest: None,
            graph_files: &files,
            target_roots: &[],
        },
    )
    .unwrap_err();
    assert!(format!("{excluded_err:#}").contains("excludeRoots excluded all configured roots"));

    let exclude_other =
        no_mistakes_core::config::v2::schema::StringOrList::One("src/other.mts".to_string());
    let (nodes, selected) = no_mistakes_core::codebase::rules::call_policy::expand_roots(
        no_mistakes_core::codebase::rules::call_policy::SharedRoots {
            rule: RULE_ID,
            root: &root,
            roots: Some(&valid_roots),
            exclude_roots: Some(&exclude_other),
            graph: &graph,
            vitest: None,
            graph_files: &files,
            target_roots: &[],
        },
    )
    .unwrap();
    assert!(!nodes.is_empty());
    assert!(!selected.is_empty());

    let bad_roots: serde_yaml::Value = serde_yaml::from_str("42").unwrap();
    let err = no_mistakes_core::codebase::rules::call_policy::expand_roots(
        no_mistakes_core::codebase::rules::call_policy::SharedRoots {
            rule: RULE_ID,
            root: &root,
            roots: Some(&bad_roots),
            exclude_roots: None,
            graph: &graph,
            vitest: None,
            graph_files: &files,
            target_roots: &[],
        },
    )
    .unwrap_err();
    let message = format!("{err:#}");
    assert!(message.contains("options.roots"), "{message}");
    assert!(message.contains("expected a sequence"), "{message}");
    assert!(!message.contains("struct "), "{message}");
}

mod file_bounded;
mod glob;
mod path_memo;
mod terminal;

mod mocked_owner;

#[test]
fn namespace_factory_callback_keeps_value_origin_without_callable_scope() {
    crate::tests::ensure_installed();
    use no_mistakes_core::codebase::dependencies::graph::{
        DepGraph, GraphBuildPlan, KnownCallTargetRef,
    };
    use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};

    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-calls/value-barrels/fixture"),
    );
    let graph = DepGraph::build_with_plan(
        &root,
        &TsConfig {
            dir: root.clone(),
            paths_dir: root.clone(),
            ..Default::default()
        },
        GraphBuildPlan {
            calls: true,
            imports: true,
            call_module_lookup: true,
            assertion_owners: true,
            ..Default::default()
        },
    )
    .unwrap();
    let yaml = include_str!(
        "../../../../test-cases/rules/forbidden-calls/value-barrels/fixture/.no-mistakes.yml"
    );
    let config: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
    let app = &config.rules[0];
    let opts = app.try_rule_options::<Options>().unwrap();
    for (side, expected) in [
        ("selected", Some("module export `src/api/**#*`")),
        ("other", None),
    ] {
        let source = root.join(format!("src/{side}/view.ts"));
        let site = graph
            .assertion_call_sites()
            .iter()
            .find(|site| site.file == source && site.source_callee == "callback")
            .expect("native callback projected from the namespace member");
        assert!(
            site.targets().any(|candidate| matches!(
                candidate.target,
                KnownCallTargetRef::ModuleExport {
                    repository_target: None,
                    ..
                }
            )),
            "{site:?}"
        );
        let finding = findings::finding_for_site_with_arguments(
            &root,
            app,
            "barrels",
            &opts,
            site,
            None,
            Some(&graph),
        );
        assert_eq!(
            finding.and_then(|finding| finding.target).as_deref(),
            expected
        );
    }
}

#[test]
fn catalog_roots_follow_configured_root_kind() {
    crate::tests::ensure_installed();
    let load = |name: &str| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-calls")
            .join(name)
            .join("fixture");
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap()
    };
    let coverage = load("coverage");
    assert!(!vitest_roots_configured(&coverage));
    assert!(!playwright_roots_configured(&coverage));

    let vitest = load("explicit-vitest-project");
    assert!(vitest_roots_configured(&vitest));
    assert!(!playwright_roots_configured(&vitest));

    let playwright = load("explicit-playwright-project");
    assert!(!vitest_roots_configured(&playwright));
    assert!(playwright_roots_configured(&playwright));

    let collection = load("playwright-collection");
    assert!(!vitest_roots_configured(&collection));
    assert!(playwright_roots_configured(&collection));
}
mod component_matrix;
