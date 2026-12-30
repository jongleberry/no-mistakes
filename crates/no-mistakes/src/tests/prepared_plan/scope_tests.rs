// no-mistakes-disable-file test-correspondence: unit tests for prepared_plan scope modules under src/tests/
use super::*;
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::dependencies::extract::{
    CallTargetIdentity, ExtractedImport, FunctionCall, ImportKind, ImportedBinding,
    ImportedBindingKind, InvocationKind,
};
use no_mistakes::codebase::dependencies::graph::GraphFiles;
use no_mistakes::codebase::test_discovery::TestRunner;
use no_mistakes::codebase::ts_resolver::ScopedImportResolver;
use no_mistakes::codebase::ts_source::{
    facts::{TsFactMap, TsFileFacts},
    FileInventory, SourceStore,
};
use no_mistakes::config::v2::schema::{Project, ProjectType};
use no_mistakes::fx::PathSet;
use std::path::PathBuf;

#[test]
fn test_framework_maps_every_runner_variant() {
    let cases = [
        (TestRunner::Dotnet, TestFramework::Dotnet),
        (TestRunner::Playwright, TestFramework::Playwright),
        (TestRunner::Vitest, TestFramework::Vitest),
        (TestRunner::Swift, TestFramework::Swift),
        (TestRunner::Python, TestFramework::Python),
        (TestRunner::Go, TestFramework::Go),
        (TestRunner::Cargo, TestFramework::Cargo),
        (TestRunner::Rails, TestFramework::Rails),
        (TestRunner::Php, TestFramework::Php),
        (TestRunner::Java, TestFramework::Java),
        (TestRunner::Kotlin, TestFramework::Kotlin),
        (TestRunner::Elixir, TestFramework::Elixir),
        (TestRunner::Dart, TestFramework::Dart),
        (TestRunner::Jest, TestFramework::Jest),
    ];
    for (runner, expected) in cases {
        assert_eq!(super::super::test_framework(runner), expected);
    }
}

#[test]
fn collect_project_seeds_covers_default_config_missing_root_and_dot_display_root() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-inventory"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "missing-root".to_string(),
        Project {
            type_: Some(ProjectType::Nextjs),
            ..Default::default()
        },
    );
    config.projects.insert(
        "vite-missing".to_string(),
        Project {
            type_: Some(ProjectType::Vitejs),
            include: vec!["src/**".to_string()],
            ..Default::default()
        },
    );
    config.projects.insert(
        "root-empty".to_string(),
        Project {
            root: Some(".".to_string()),
            include: vec!["does-not-match/**".to_string()],
            ..Default::default()
        },
    );

    let discovery_files = vec![root.join("app/src/core/calc.ts")];
    let mut seen = PathSet::default();
    let mut seed_files = Vec::new();
    let output = super::super::scope_projects::collect_project_seeds(
        super::super::scope_projects::ProjectSeedScope {
            root: &root,
            config: &config,
            config_path: None,
            sources: &SourceStore::new(Arc::new(FileInventory::from_paths(&[]))),
            discovery_files: &discovery_files,
        },
        &super::super::scope_server_routes::ServerRouteProjects::default(),
        None,
        &mut seen,
        &mut seed_files,
    )
    .unwrap();

    assert_eq!(output.added_count, 0);
    assert!(output.projects.iter().all(|project| project.files == 0));
    assert_eq!(output.warnings.len(), 2);
    assert!(output
        .warnings
        .iter()
        .all(|w| w.r#type == "project-include-empty" && w.file == ".no-mistakes.yml"));
    assert!(output
        .warnings
        .iter()
        .any(|w| w.message.contains("vite-missing")));
    assert!(output
        .warnings
        .iter()
        .any(|w| w.message.contains("root-empty") && w.message.contains("`.`")));
}

#[test]
fn server_route_matching_uses_project_relative_and_repo_relative_globs() {
    let root = PathBuf::from("/repo");
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "backend".to_string(),
        Project {
            type_: Some(ProjectType::Server),
            root: Some("backend".to_string()),
            routes: vec![
                "api/**".to_string(),
                "backend/legacy/**".to_string(),
                "/handlers/**".to_string(),
            ],
            ..Default::default()
        },
    );

    let projects =
        super::super::scope_server_routes::ServerRouteProjects::collect(&root, &config).unwrap();
    let backend = projects.get("backend").unwrap();
    assert!(backend.matches_route(&root, &root.join("backend/api/users.ts")));
    assert!(backend.matches_route(&root, &root.join("backend/legacy/users.ts")));
    assert!(backend.matches_route(&root, &root.join("backend/handlers/users.ts")));
    assert!(!backend.matches_route(&root, &root.join("backend/workers/email.ts")));
    assert!(!backend.matches_route(&root, &root.join("other/api/users.ts")));
    assert!(projects.contains_project_path(&root, &root.join("backend/workers/email.ts")));
    assert!(!projects.contains_project_path(&root, &root.join("web/app/page.tsx")));

    let backend_glob = globset::GlobBuilder::new("backend/**/*.ts")
        .literal_separator(false)
        .build()
        .unwrap();
    let mut backend_globs = globset::GlobSetBuilder::new();
    backend_globs.add(backend_glob);
    let backend_globset = backend_globs.build().unwrap();
    assert!(!backend.matches_seed(&root, &root.join("backend/workers/email.ts"), None));
    assert!(backend.matches_seed(
        &root,
        &root.join("backend/workers/email.ts"),
        Some(&backend_globset),
    ));
    assert!(!backend.matches_seed(
        &root,
        &root.join("other/api/users.ts"),
        Some(&backend_globset),
    ));
    assert!(projects.matches_seed_path(&root, &root.join("backend/api/users.ts"), None,));
    assert!(!projects.matches_seed_path(
        &root,
        &root.join("web/app/page.tsx"),
        Some(&backend_globset),
    ));
}

#[test]
fn server_route_matching_resolves_absolute_project_roots() {
    let root = PathBuf::from("/repo");
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "backend".to_string(),
        Project {
            type_: Some(ProjectType::Server),
            root: Some("/repo/backend".to_string()),
            routes: vec!["api/**".to_string(), "backend/legacy/**".to_string()],
            ..Default::default()
        },
    );

    let projects =
        super::super::scope_server_routes::ServerRouteProjects::collect(&root, &config).unwrap();
    let backend = projects.get("backend").unwrap();
    assert!(backend.matches_route(&root, &root.join("backend/api/users.ts")));
    assert!(backend.matches_route(&root, &root.join("backend/legacy/users.ts")));
    assert!(!backend.matches_route(&root, &root.join("backend/workers/email.ts")));
}

#[test]
fn collect_explicit_inputs_preserves_structured_and_parses_unstructured_entrypoints() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-inventory"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let empty_collected = crate::tests::changed_files::ChangedFiles {
        files: Vec::new(),
        inventory_files: Vec::new(),
        manual_aliases: Default::default(),
        deleted: Vec::new(),
        git_files: Vec::new(),
        manual_files: Vec::new(),
        authoritative_files: Vec::new(),
        diff_files: Vec::new(),
        unknown_files: Vec::new(),
    };
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.entrypoints = vec![
        "shared/format.ts#format".to_string(),
        "app/src/core/calc.ts#add".to_string(),
        "shared/unused.ts".to_string(),
    ];
    args.entrypoint_symbols = vec![None, Some("add".to_string()), Some("unused".to_string())];

    let inputs = super::super::scope::collect_explicit_inputs(
        &root,
        &args,
        &NoMistakesConfig::default(),
        &empty_collected,
        &super::super::scope_server_routes::ServerRouteProjects::default(),
        None,
    );
    assert!(inputs.contains(&root.join("shared/format.ts")));
    assert!(inputs.contains(&root.join("shared/unused.ts")));
    assert!(!inputs.contains(&root.join("app/src/core/calc.ts")));
}

#[test]
fn frontier_facts_complete_rejects_missing_and_operational_error_facts() {
    let root = PathBuf::from("/repo");
    let ok = root.join("backend/api/ok.ts");
    let failed = root.join("backend/api/failed.ts");
    let missing = root.join("backend/api/missing.ts");
    let mut facts = TsFactMap::new();
    facts.insert(ok.clone(), TsFileFacts::default());
    facts.insert(
        failed.clone(),
        TsFileFacts {
            operational_error: Some("read failed".to_string()),
            ..Default::default()
        },
    );

    assert!(super::super::closure_edges::frontier_facts_complete(
        std::slice::from_ref(&ok),
        &facts,
    ));
    assert!(!super::super::closure_edges::frontier_facts_complete(
        &[ok.clone(), failed],
        &facts,
    ));
    assert!(!super::super::closure_edges::frontier_facts_complete(
        &[ok, missing],
        &facts,
    ));
}

#[test]
fn advance_frontier_covers_missing_facts_computed_imports_assets_and_vitest_calls() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-inventory"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("app/src/core/calc.ts")];
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();

    let discovery_lookup = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        prepared.discovery_files.clone(),
        Vec::new(),
        &prepared.excluded_configs,
    );
    let session = AnalysisSession::disabled();
    let resolver = ScopedImportResolver::new_in_session(
        &prepared.tsconfig_catalog,
        &discovery_lookup,
        session.as_ref(),
    );

    let entry = root.join("vitest.config.ts");
    let missing = root.join("missing.ts");
    let facts = TsFileFacts {
        imports: vec![
            ExtractedImport {
                specifier: "./dyn".to_string(),
                kind: ImportKind::Dynamic,
                line: 1,
                function_scope: None,
                function_scope_id: None,
                side_effect_only: false,
                re_export: false,
                runtime_reachable: true,
                mixed_type_and_value: false,
                computed: true,
            },
            ExtractedImport {
                specifier: "./app/docs.md".to_string(),
                kind: ImportKind::Static,
                line: 2,
                function_scope: None,
                function_scope_id: None,
                side_effect_only: false,
                re_export: false,
                runtime_reachable: false,
                mixed_type_and_value: false,
                computed: false,
            },
            ExtractedImport {
                specifier: "/abs/asset.css".to_string(),
                kind: ImportKind::Static,
                line: 3,
                function_scope: None,
                function_scope_id: None,
                side_effect_only: false,
                re_export: false,
                runtime_reachable: false,
                mixed_type_and_value: false,
                computed: false,
            },
            ExtractedImport {
                specifier: "./app/src/core/calc.ts".to_string(),
                kind: ImportKind::Static,
                line: 4,
                function_scope: None,
                function_scope_id: None,
                side_effect_only: false,
                re_export: false,
                runtime_reachable: false,
                mixed_type_and_value: false,
                computed: false,
            },
        ],
        imported_bindings: vec![ImportedBinding {
            specifier: "vitest".to_string(),
            local: "vi".to_string(),
            imported: "vi".to_string(),
            kind: ImportedBindingKind::Named,
            is_type_only: false,
        }],
        function_calls: vec![
            FunctionCall {
                caller: None,
                caller_id: None,
                syntactic_caller: None,
                callee: "vi.importActual".to_string(),
                line: 5,
                offset: 0,
                is_callback: false,
                invocation: InvocationKind::Call,
                target_identity: CallTargetIdentity::Unknown,
                callee_binding_scope: None,
                static_arg: Some("./shared/format.ts".to_string()),
            },
            FunctionCall {
                caller: None,
                caller_id: None,
                syntactic_caller: None,
                callee: "vi.importMock".to_string(),
                line: 6,
                offset: 0,
                is_callback: false,
                invocation: InvocationKind::Call,
                target_identity: CallTargetIdentity::Unknown,
                callee_binding_scope: None,
                static_arg: None,
            },
        ]
        .into(),
        ..Default::default()
    };

    let explicit_set = PathSet::default();
    let mut files = super::super::closure_edges::ClosureFiles::default();
    let next = super::super::closure_edges::advance_frontier(
        &[missing.clone(), entry.clone()],
        |path| (path == &entry).then_some(&facts),
        &super::super::closure_edges::ClosureScope {
            session: &session,
            jest: Vec::new(),
            resolver: &resolver,
            workspace: prepared.prepared_graph_config.workspace(),
            lookup: &discovery_lookup,
            explicit_set: &explicit_set,
            excluded_configs: &prepared.excluded_configs,
            emitted_sources: &crate::fx::fx_map(),
        },
        &mut files,
    );

    assert!(files.paths.contains(&root.join("app/docs.md")));
    assert!(files.paths.contains(&root.join("app/src/core/calc.ts")));
    assert!(files.paths.contains(&root.join("shared/format.ts")));
    assert!(next.contains(&root.join("app/src/core/calc.ts")));
    assert!(next.contains(&root.join("shared/format.ts")));
    assert!(!next.contains(&root.join("app/docs.md")));
}

#[test]
fn scoped_project_plan_parses_only_in_scope_files_once() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-inventory"),
    );

    for (framework, changed_rel) in [
        (TestFramework::Vitest, "app/src/core/calc.ts"),
        (TestFramework::Playwright, "e2e/home.spec.ts"),
    ] {
        let fixture = crate::test_support::materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        let mut args = framework_args(&root, framework);
        args.changed_file = vec![root.join(changed_rel)];
        crate::ast::begin_parse_count(&root);
        let plan = crate::tests::plan::detailed_plan(&args).unwrap();
        let counts = crate::ast::finish_parse_count(&root);

        assert!(!plan.selected_tests.is_empty(), "{framework:?}: {plan:#?}");
        assert!(
            counts.values().all(|count| *count == 1),
            "{framework:?} must parse each analyzed file at most once: {counts:#?}"
        );
        for excluded in [
            "unrelated/noise-a.ts",
            "unrelated/noise-b.ts",
            "unrelated/noise-c.ts",
            "shared/unused.ts",
            "archive/legacy.ts",
            "archive/legacy.test.ts",
            "api/migrations/001_init.ts",
        ] {
            assert!(
                !counts.contains_key(&root.join(excluded)),
                "{framework:?} must not parse out-of-scope or skipped file {excluded}: {counts:#?}"
            );
        }
        assert!(
            counts.contains_key(&root.join("shared/format.ts")),
            "{framework:?} must follow imported dependency shared/format.ts: {counts:#?}"
        );
    }
}

#[test]
fn playwright_and_tsconfig_diagnostics_keep_distinct_warning_types() {
    use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind as Kind;
    for (kind, expected) in [
        (Kind::AmbiguousOwnership, "tsconfig-ambiguous-ownership"),
        (Kind::InvalidConfig, "tsconfig-invalid-config"),
        (Kind::InvalidExtends, "tsconfig-invalid-extends"),
        (Kind::InvalidReference, "tsconfig-invalid-reference"),
        (Kind::UnresolvedPlaywrightProjects, "test-config-fallback"),
        (Kind::DotnetMsbuildFallback, "dotnet-msbuild-fallback"),
        (Kind::UnanalyzableGoSource, "unanalyzable-go-source"),
        (Kind::UnreadableSource, "unreadable-source"),
        (Kind::UnreadRustInclude, "unread-rust-include"),
        (Kind::UnconfiguredLanguage, "unconfigured-language"),
        (Kind::JsdocImport, "jsdoc-import"),
        (Kind::ComputedImport, "computed-import"),
        (Kind::DeletedEntrypoint, "deleted-entrypoint"),
        (Kind::MissingTraversalRoot, "missing-traversal-root"),
        (Kind::UnknownTypesVersion, "unknown-types-version"),
        (Kind::UnreadableLaunchFolder, "unreadable-launch-folder"),
        (Kind::UnplacedRustName, "unplaced-rust-name"),
        (Kind::UnprovenPythonReceiver, "unproven-python-receiver"),
        (Kind::EmptyQueueGlob, "empty-queue-glob"),
        (Kind::UnreadableMarkdown, "unreadable-markdown"),
    ] {
        assert_eq!(
            crate::tests::unresolved_config::warning_type(kind),
            expected
        );
    }
}

#[test]
fn mixed_type_import_closure_selects_tests_for_type_and_runtime_targets() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/importers/dual-type-target"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    for changed in ["packages/api/types.ts", "packages/api/runtime.ts"] {
        let mut args = framework_args(&root, TestFramework::Vitest);
        args.changed_file = vec![root.join(changed)];
        let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
        let plan =
            crate::tests::plan::generate_plan_with_prepared(prepared.args(), &prepared, None)
                .unwrap();

        assert!(!plan.fallback_triggered, "{changed} fell back: {plan:#?}");
        assert!(
            plan.selected_tests
                .iter()
                .any(|test| test.test_file == "tests/dual-label.test.ts"),
            "{changed} did not select the mixed consumer test: {plan:#?}"
        );
    }
}
