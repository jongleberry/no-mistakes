use super::*;
use no_mistakes_core::codebase::dependencies::RelationshipArg;

#[test]
fn overlapping_exceptions_are_used_and_stale_targets_require_full_source_scope() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/unused-allow-forbidden"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let opts: Options = config.rules[0].try_rule_options().unwrap();
    let tsconfig = resolve_tsconfig(&root, None).unwrap();
    let graph =
        DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::imports_and_workspace())
            .unwrap();
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let (findings, _) = check_rule_application(
        &root,
        &config,
        &config.rules[0],
        &opts,
        &graph,
        application_scope(None, None, Some(&sources)),
    )
    .unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    assert_eq!(findings[0].target.as_deref(), Some("clean.ts"));
    let mut narrowed = config.clone();
    narrowed.rules[0].include = vec!["target.ts".into()];
    let (findings, _) = check_rule_application(
        &root,
        &narrowed,
        &narrowed.rules[0],
        &opts,
        &graph,
        application_scope(None, None, Some(&sources)),
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn dynamic_resources_cannot_prove_an_allow_entry_unused() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/unused-allow-forbidden"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let mut opts: Options = config.rules[0].try_rule_options().unwrap();
    opts.relationships.clear();
    let graph = DepGraph::build_with_plan(
        &root,
        &resolve_tsconfig(&root, None).unwrap(),
        GraphBuildPlan {
            resources: true,
            ..GraphBuildPlan::imports_and_workspace()
        },
    )
    .unwrap();
    assert!(graph
        .resource_diagnostics()
        .iter()
        .any(|diagnostic| diagnostic.consumer.ends_with("accessor.ts")));
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let (findings, _) = check_rule_application(
        &root,
        &config,
        &config.rules[0],
        &opts,
        &graph,
        application_scope(None, None, Some(&sources)),
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn an_unsupported_glob_cannot_prove_an_allow_entry_unused() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/unused-allow-unsupported-glob"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let opts: Options = config.rules[0].try_rule_options().unwrap();
    let tsconfig = resolve_tsconfig(&root, None).unwrap();
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let unused_entries = |resources| {
        let plan = GraphBuildPlan {
            resources,
            ..GraphBuildPlan::imports_and_workspace()
        };
        let graph = DepGraph::build_with_plan(&root, &tsconfig, plan).unwrap();
        let scope = application_scope(None, None, Some(&sources));
        let (findings, _) =
            check_rule_application(&root, &config, &config.rules[0], &opts, &graph, scope).unwrap();
        findings
            .into_iter()
            .filter_map(|finding| finding.target)
            .collect::<Vec<_>>()
    };
    assert!(unused_entries(true).is_empty());
    // A graph without resource edges never expands the glob.
    assert_eq!(unused_entries(false), ["clean.ts"]);
}

#[test]
fn a_dynamic_read_in_a_test_body_hides_only_entries_of_rules_that_reach_it() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/unused-allow-test-body"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let plan = GraphBuildPlan {
        resources: true,
        ..GraphBuildPlan::imports_and_workspace()
    };
    let graph =
        DepGraph::build_with_plan(&root, &resolve_tsconfig(&root, None).unwrap(), plan).unwrap();
    let diagnostics = graph.resource_diagnostics();
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    assert!(diagnostics.iter().all(|read| read.module_closure));
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let unused_entries = |rule: usize| {
        let rule = &config.rules[rule];
        let opts: Options = rule.try_rule_options().unwrap();
        let scope = application_scope(None, None, Some(&sources));
        let (findings, _) =
            check_rule_application(&root, &config, rule, &opts, &graph, scope).unwrap();
        findings
            .into_iter()
            .filter_map(|finding| finding.target)
            .collect::<Vec<_>>()
    };
    assert_eq!(unused_entries(0), ["src/clean.ts"]);
    assert!(unused_entries(1).is_empty());
}

#[test]
fn dotnet_diagnostics_are_scoped_to_reachable_applications_and_edges() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget-unrelated-broken-project"),
    );
    let graph_files = no_mistakes_core::codebase::dependencies::graph::GraphFiles::discover(&root);
    let tsconfig = resolve_tsconfig(&root, None).unwrap();
    let config_path = root.join(".no-mistakes.yml");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let graph = DepGraph::build_with_plan_and_files_config(
        &root,
        &tsconfig,
        GraphBuildPlan::all(),
        &graph_files,
        Some(&config_path),
    )
    .unwrap();

    // CleanApp does not reach BrokenApp: no dotnet diagnostics, and unused-allow is audited.
    let clean_opts: Options = config.rules[0].try_rule_options().unwrap();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(graph_files.all());
    let (clean_findings, clean_diags) = check_rule_application(
        &root,
        &config,
        &config.rules[0],
        &clean_opts,
        &graph,
        application_scope(None, None, Some(&sources)),
    )
    .unwrap();
    assert!(clean_diags.is_empty(), "{clean_diags:?}");
    assert!(
        clean_findings.iter().any(|f| f.rule == "unused-allow-entry"
            && f.target.as_deref() == Some("src/CleanApp/Unused.cs")),
        "{clean_findings:?}"
    );

    // BrokenApp with relationships=[Http] (dotnet plan without DotnetProjectDependency) still reports its diagnostic.
    let mut broken_using_opts: Options = config.rules[0].try_rule_options().unwrap();
    broken_using_opts.roots = vec!["src/BrokenApp/Service.cs".to_string()];
    broken_using_opts.relationships =
        vec![no_mistakes_core::codebase::dependencies::RelationshipArg::Http];
    let (_, broken_using_diags) = check_rule_application(
        &root,
        &config,
        &config.rules[0],
        &broken_using_opts,
        &graph,
        application_scope(None, None, Some(&sources)),
    )
    .unwrap();
    assert_eq!(broken_using_diags.len(), 1, "{broken_using_diags:?}");

    // Import-only relationship skips dotnet diagnostics even on BrokenApp.
    let mut import_only_opts = broken_using_opts;
    import_only_opts.relationships =
        vec![no_mistakes_core::codebase::dependencies::RelationshipArg::Import];
    let (_, import_only_diags) = check_rule_application(
        &root,
        &config,
        &config.rules[0],
        &import_only_opts,
        &graph,
        application_scope(None, None, Some(&sources)),
    )
    .unwrap();
    assert!(import_only_diags.is_empty(), "{import_only_diags:?}");
}

#[test]
fn dotnet_diagnostics_include_projects_reached_via_non_project_edges() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget-reached-via-route",
        ),
    );
    let graph_files = no_mistakes_core::codebase::dependencies::graph::GraphFiles::discover(&root);
    let tsconfig = resolve_tsconfig(&root, None).unwrap();
    let config_path = root.join(".no-mistakes.yml");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let graph = DepGraph::build_with_plan_and_files_config(
        &root,
        &tsconfig,
        GraphBuildPlan::all(),
        &graph_files,
        Some(&config_path),
    )
    .unwrap();
    let opts: Options = config.rules[0].try_rule_options().unwrap();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(graph_files.all());
    let (_, diags) = check_rule_application(
        &root,
        &config,
        &config.rules[0],
        &opts,
        &graph,
        application_scope(None, None, Some(&sources)),
    )
    .unwrap();
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert!(
        diags[0].path.ends_with("src/BrokenApp/BrokenApp.csproj"),
        "{diags:?}"
    );
}

#[test]
fn an_unread_page_cannot_prove_an_allow_entry_unused() {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/unused-allow-unread-markdown"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let plan = GraphBuildPlan {
        resources: true,
        markdown: true,
        ..GraphBuildPlan::imports_and_workspace()
    };
    let graph =
        DepGraph::build_with_plan(&root, &resolve_tsconfig(&root, None).unwrap(), plan).unwrap();
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let unused_entries = |rule: usize, relationships: &[RelationshipArg]| {
        let rule = &config.rules[rule];
        let mut opts: Options = rule.try_rule_options().unwrap();
        opts.relationships = relationships.to_vec();
        let scope = application_scope(None, None, Some(&sources));
        let (findings, _) =
            check_rule_application(&root, &config, rule, &opts, &graph, scope).unwrap();
        findings
            .into_iter()
            .filter_map(|finding| finding.target)
            .collect::<Vec<_>>()
    };
    let with_pages = [RelationshipArg::Resource, RelationshipArg::Md];
    assert!(unused_entries(0, &with_pages).is_empty());
    assert_eq!(unused_entries(1, &with_pages), ["src/clean.ts"]);
    // A rule that does not follow page links loses nothing.
    assert_eq!(
        unused_entries(0, &[RelationshipArg::Resource]),
        ["src/clean.ts"]
    );
}
