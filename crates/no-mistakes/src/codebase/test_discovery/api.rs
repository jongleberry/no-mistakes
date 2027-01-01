pub fn discover_tests(root: &Path, config: &NoMistakesConfig, runner: TestRunner) -> Result<DiscoveredTests> {
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(root);
    discover_tests_with_snapshot(root, config, runner, &snapshot)
}

#[doc(hidden)]
pub fn discover_tests_with_snapshot(
    root: &Path, config: &NoMistakesConfig, runner: TestRunner,
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
) -> Result<DiscoveredTests> {
    let visible_paths = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    let tsconfig = crate::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
        None, root, &visible_paths, &sources,
    )?;
    if runner == TestRunner::Cargo {
        return discover_cargo_tests_with_sources(root, config, &visible_paths, &sources);
    }
    if runner == TestRunner::Dotnet {
        return discover_dotnet_tests_with_sources(
            root,
            config,
            &visible_paths,
            &tsconfig,
            &sources,
        );
    }
    let mut discovered = discover_tests_from_visible_with_sources(root, config, runner, &visible_paths, &tsconfig, Some(&sources))?;
    if runner == TestRunner::Python {
        configure_python_tests(root, &sources, &config.tests.python, &mut discovered);
    }
    if runner == TestRunner::Kotlin {
        let mut tasks = KotlinTasks::default();
        for (path, targets) in &mut discovered.targets_by_path {
            let file = crate::codebase::ts_source::relative_slash_path(root, path);
            for target in targets {
                if let Some(message) = tasks.resolve(root, &sources, &file, target) {
                    discovered.warnings.push(crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning {
                        r#type: "kotlin-task-unresolved".into(), file: file.clone(), message
                    });
                }
            }
        }
    }
    Ok(discovered)
}

#[doc(hidden)]
pub fn discover_tests_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) -> Result<DiscoveredTests> {
    if runner == TestRunner::Cargo {
        // This compatibility entrypoint owns its supplied visible inventory.
        // Prepared callers use the existing owner/store below.
        let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, visible_paths);
        return discover_cargo_tests_with_sources(root, config, visible_paths, &snapshot.source_store_for(root));
    }
    if runner == TestRunner::Dotnet {
        let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, visible_paths);
        return discover_dotnet_tests_with_sources(
            root,
            config,
            visible_paths,
            tsconfig,
            &snapshot.source_store_for(root),
        );
    }
    discover_tests_from_visible_with_sources(root, config, runner, visible_paths, tsconfig, None)
}

include!("visible_discovery.rs");

#[doc(hidden)]
pub fn discover_tests_from_prepared_projects(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    prepared: &PreparedTestProjects,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Result<DiscoveredTests> {
    discover_tests_from_prepared_projects_with_lang_facts(
        root, config, runner, prepared, visible_paths, tsconfig, sources, true,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper matching discover_tests_from_prepared_projects plus retain_lang_facts"
)]
fn discover_tests_from_prepared_projects_with_lang_facts(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    prepared: &PreparedTestProjects,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    retain_lang_facts: bool,
) -> Result<DiscoveredTests> {
    if runner == TestRunner::Cargo {
        return Ok(prepared.cargo_targets.as_ref().map(|catalog| catalog.discover(root, prepared.discovery_files()))
            .unwrap_or_default());
    }
    let projects = prepared.requested_projects(runner).transpose()?
        .ok_or_else(|| anyhow::anyhow!("{} runner projects were not prepared", runner.as_str()))?;
    let mut discovered = discover_from_projects_from_files(
        DiscoveryRequest::new(root, config, runner, visible_paths, tsconfig)
            .with_swift_facts(prepared.swift_facts.as_ref())
            .with_sources(sources).with_go_module_boundaries(prepared.go_module_boundaries.as_ref())
            .with_linked_tests((!prepared.linked_discovery_tests.is_empty()).then_some(&prepared.linked_discovery_tests))
            .with_lang_facts(retain_lang_facts),
        projects,
        match runner {
            TestRunner::Vitest => Some(TestRunner::Playwright),
            TestRunner::Playwright => Some(TestRunner::Vitest),
            _ => None,
        }
        .map(|reserved_runner| {
            prepared
                .projects_if_prepared(reserved_runner)
                .unwrap_or_else(|| {
                    projects::explicit_policy_projects(root, config, reserved_runner)
                })
        }),
        prepared.discovery_files(),
    )?;
    if runner == TestRunner::Go {
        go_commands::finish(&mut discovered, root, config, visible_paths, sources, prepared.go_work.as_ref());
    }
    Ok(discovered)
}

pub fn discovered_test_globs(root: &Path, config: &NoMistakesConfig, runner: TestRunner) -> Result<Option<Vec<String>>> {
    let discovered = discover_tests(root, config, runner)?;
    Ok(discovered_globs(root, discovered))
}

#[doc(hidden)]
pub fn discovered_test_globs_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) -> Result<Option<Vec<String>>> {
    let discovered = discover_tests_from_visible(root, config, runner, visible_paths, tsconfig)?;
    Ok(discovered_globs(root, discovered))
}

fn discovered_globs(root: &Path, discovered: DiscoveredTests) -> Option<Vec<String>> {
    if discovered.tests.is_empty() { return None; }
    Some(discovered.tests.iter().map(|path| {
        literal_path_glob(&crate::codebase::ts_source::relative_slash_path(root, path))
    }).collect())
}

pub fn project_filters(root: &Path, config: &NoMistakesConfig) -> Vec<(TestRunner, ProjectTestFilter)> {
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(root);
    let visible_paths = snapshot.paths_for(root);
    project_filters_from_visible_paths(root, config, &visible_paths)
}

#[doc(hidden)]
pub fn project_filters_from_visible_paths(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> Vec<(TestRunner, ProjectTestFilter)> {
    let tsconfig = resolve_tsconfig_lossy(root, visible_paths);
    project_filters_from_visible(root, config, visible_paths, &tsconfig)
}

#[doc(hidden)]
pub fn project_filters_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) -> Vec<(TestRunner, ProjectTestFilter)> {
    filters_with_sources(root, config, visible_paths, tsconfig, None)
}

include!("check_filter.rs");

fn record_project_filters_call() {
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("test_filter.project_filters", 1);
    }
}

include!("cargo_api.rs");
