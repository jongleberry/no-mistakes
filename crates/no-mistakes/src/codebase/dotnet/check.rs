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
    errors: impl Iterator<Item = (std::path::PathBuf, String)>,
    projects: &[super::DotnetConfigProject],
    additional: impl Fn(&std::path::PathBuf) -> bool,
    consumer: &str,
) -> Vec<CheckFailure> {
    let root = super::normalize_path(root);
    let configured = projects
        .iter()
        .map(|project| {
            super::normalize_path(&crate::config::resolve(&root, Path::new(&project.project)))
        })
        .collect::<crate::fx::FxHashSet<_>>();
    let mut failures = Vec::new();
    let mut missing = Vec::new();
    for (path, reason) in errors {
        if !(configured.contains(&path) || additional(&path)) {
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
    missing.sort();
    if let Some((_, message)) = missing.first() {
        let names = missing
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        failures.push(CheckFailure::new(
            consumer,
            format!("{message}; using static project analysis for {names}"),
        ));
    }
    failures.sort();
    failures
}
