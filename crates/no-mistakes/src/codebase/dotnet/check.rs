use crate::codebase::{
    check_facts::CheckFactMap,
    check_outcome::CheckFailure,
    dependencies::graph::GraphBuildPlan,
    rules::{production_exports_test_only, server_route_client_boundary},
    ts_source::SourceStore,
};
use crate::config::v2::NoMistakesConfig;
use crate::invocation::RepoPath;
use std::path::Path;

// A traversal in the same batch may have a wider graph. Only the plan selected
// for this check and its native rules determine whether project facts matter.
#[doc(hidden)]
pub fn msbuild_failures(
    root: &Path,
    config: &NoMistakesConfig,
    graph_plan: Option<GraphBuildPlan>,
    facts: &CheckFactMap,
    sources: &SourceStore,
) -> Vec<CheckFailure> {
    let mut errors = sources.msbuild_errors().peekable();
    if errors.peek().is_none() {
        return Vec::new();
    }
    let files = facts.graph_file_universe();
    let exports = production_exports_test_only::uses_csharp_projects(root, config, files);
    let blocking = exports
        || graph_plan.is_some_and(GraphBuildPlan::needs_dotnet_facts)
        || server_route_client_boundary::uses_csharp_projects(root, config, facts.files());
    let consumer = if blocking {
        "dotnet"
    } else {
        "dotnet-test-filter"
    };
    let projects = super::configured_projects(root, &config.tests.dotnet);
    project_failures(
        root,
        errors,
        &projects,
        |path| exports && files.contains(path),
        consumer,
    )
}

pub(crate) fn project_failures(
    root: &Path,
    errors: impl Iterator<Item = crate::codebase::ts_source::MsbuildError>,
    projects: &[super::DotnetConfigProject],
    additional: impl Fn(&std::path::PathBuf) -> bool,
    consumer: &str,
) -> Vec<CheckFailure> {
    project_failures_with_files(root, errors, projects, additional, consumer, |names| {
        names.join(", ")
    })
}

pub(crate) fn project_failures_with_files(
    root: &Path,
    errors: impl Iterator<Item = crate::codebase::ts_source::MsbuildError>,
    projects: &[super::DotnetConfigProject],
    additional: impl Fn(&std::path::PathBuf) -> bool,
    consumer: &str,
    render: impl Fn(Vec<String>) -> String,
) -> Vec<CheckFailure> {
    use crate::codebase::ts_source::MsbuildError;

    let root = super::normalize_path(root);
    let configured = projects
        .iter()
        .map(|project| {
            super::normalize_path(&crate::config::resolve(&root, Path::new(&project.project)))
        })
        .collect::<crate::fx::FxHashSet<_>>();
    let in_scope = |path: &std::path::PathBuf| configured.contains(path) || additional(path);
    let mut failures = Vec::new();
    let mut missing = Vec::new();
    for record in errors {
        match record {
            MsbuildError::Project { path, reason } => {
                if !in_scope(&path) {
                    continue;
                }
                let file = path.strip_prefix(&root).unwrap_or(&path);
                let message = reason.replace(&RepoPath::slash_os_display(&root), ".");
                if message.starts_with("dotnet executable unavailable:") {
                    missing.push((RepoPath::slash_os_display(file), message));
                    continue;
                }
                let message = if message.starts_with("dotnet msbuild ") {
                    format!("{message}; using static project analysis")
                } else {
                    message
                };
                let mut failure = CheckFailure::new(consumer, message);
                failure.file = Some(file.to_owned());
                failures.push(failure);
            }
            MsbuildError::Import {
                file,
                reason,
                projects: affected,
            } => {
                let mut names: Vec<String> = affected
                    .iter()
                    .filter(|path| in_scope(path))
                    .map(|path| {
                        RepoPath::slash_os_display(path.strip_prefix(&root).unwrap_or(path))
                    })
                    .collect();
                if names.is_empty() {
                    continue;
                }
                names.sort();
                names.dedup();
                let rel_file = file.strip_prefix(&root).unwrap_or(&file);
                let label = RepoPath::slash_os_display(rel_file);
                let reason = reason.replace(&RepoPath::slash_os_display(&root), ".");
                let mut failure = CheckFailure::new(
                    consumer,
                    format!(
                        "imported MSBuild file `{label}` has invalid MSBuild XML: {reason} (affects {})",
                        render(names)
                    ),
                );
                failure.file = Some(rel_file.to_owned());
                failures.push(failure);
            }
        }
    }
    missing.sort();
    if let Some((_, message)) = missing.first() {
        let message = message.clone();
        let names = missing
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        failures.push(CheckFailure::new(
            consumer,
            format!(
                "{message}; using static project analysis for {}",
                render(names)
            ),
        ));
    }
    failures.sort();
    failures
}
