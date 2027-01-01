/// Keep runner discovery on its own resolver projection, but share the
/// request's inventory and MSBuild evaluations with the dependency graph.
#[doc(hidden)]
pub fn check_test_filter(
    root: &Path,
    config: &NoMistakesConfig,
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
) -> crate::codebase::test_filter::TestFileFilter {
    let paths = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    crate::codebase::test_filter::TestFileFilter::from_visible_with_sources(
        root,
        config,
        &paths,
        Some(&sources),
    )
}

fn filters_with_sources(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Vec<(TestRunner, ProjectTestFilter)> {
    record_project_filters_call();
    [
        TestRunner::Dotnet,
        TestRunner::Vitest,
        TestRunner::Playwright,
        TestRunner::Bun,
        TestRunner::Node,
        TestRunner::Jest,
        TestRunner::Swift,
        TestRunner::Python,
        TestRunner::Go,
        TestRunner::Cargo,
        TestRunner::Rails,
        TestRunner::Php,
        TestRunner::Java,
        TestRunner::Kotlin,
        TestRunner::Elixir,
        TestRunner::Dart,
    ]
    .into_iter()
    .flat_map(|runner| {
        projects::runner_projects_lossy_with_sources(
            root,
            config,
            runner,
            visible_paths,
            tsconfig,
            sources,
        )
        .into_iter()
        .filter(|project| project.directory_fallback.is_none())
        .flat_map(move |project| classification_filters(runner, &project))
        .map(move |filter| (runner, filter))
    })
    .collect()
}

/// Generic impact and checks classify files across modes. Runner target discovery
/// must only advertise tests that its ordinary invocation actually collects.
fn classification_filters(runner: TestRunner, project: &ConfigProject) -> Vec<ProjectTestFilter> {
    let primary = if runner == TestRunner::Jest {
        compile_project_filter(project)
    } else {
        runner_primary_filter(runner, project)
    };
    let suites = project
        .additional_suites
        .iter()
        .filter_map(|suite| suite_filter(runner, suite).ok());
    // A configured suite can still claim these files. Only suppress the
    // generic filename fallback when no suite actually collects them.
    let folders = &project.any_folder;
    let displaced = &folders.displaced_defaults;
    let boundary = (!displaced.is_empty() && primary.is_ok())
        .then(|| ProjectTestFilter::vitest(displaced, displaced, &[]).ok())
        .flatten();
    // An unread sibling project may still collect a test below any folder.
    let possible = (!folders.include.is_empty())
        .then(|| ProjectTestFilter::vitest(&[], &folders.exclude, &folders.include).ok())
        .flatten();
    primary
        .into_iter()
        .chain(suites)
        .chain(boundary)
        .chain(possible)
        .collect()
}
