mod attribute_types;
mod central_packages;
mod check;
mod config;
pub use check::msbuild_failures;
pub(crate) use check::{project_failures, project_failures_with_files};
mod csharp;
mod csharp_attributes;
mod csharp_declarations;
pub mod csharp_exports;
mod csharp_exports_helpers;
mod csharp_exports_scope;
mod csharp_exports_walk;
pub(crate) mod csharp_file_reads;
#[doc(hidden)]
pub mod csharp_http;
pub(crate) mod csharp_invocations;
mod csharp_member_refs;
mod csharp_namespaces;
mod csharp_text_refs;
mod csharp_type_shape;
mod demand;
mod dependency_diff;
mod dependency_fingerprint;
mod index;
pub(crate) use demand::InvocationDemand;
mod linked_items;
mod msbuild_paths;
mod project;
mod project_index;
mod project_items;
mod project_static;
mod project_visibility;
pub(crate) mod receiver_resolution;
mod route_scan;
mod type_model;
mod types;
use project::parse_project;
use std::path::{Path, PathBuf};

pub(crate) use central_packages::central_package_imports;
pub use config::configured_projects;
pub(crate) use config::configured_projects_with_diagnostics;
#[doc(hidden)]
pub use config::is_dotnet_lockfile;
pub use config::MALFORMED_SLNX_PREFIX;
#[doc(hidden)]
pub use config::{is_solution_path, parse_solution_projects_for_path};
#[doc(hidden)]
pub use dependency_diff::{
    dependency_only_central_packages_change, dependency_only_lockfile_change,
    dependency_only_project_change, DotnetDependencyDiagnostic,
};
pub(crate) use project_visibility::project_compiles_file;
#[doc(hidden)]
pub fn resolve_msbuild_path(base: &Path, raw: &str) -> PathBuf {
    let slash = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(raw));
    let slash_path = Path::new(&slash);
    if slash_path.is_absolute() {
        return normalize_path(slash_path);
    }
    normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
        base, &slash,
    ))
}
#[doc(hidden)]
pub use project_index::{configured_source_files, ProjectOwner};
#[doc(hidden)]
pub use route_scan::dotnet_may_affect_swift_plan;
pub(crate) use types::DotnetConfiguredProjects;
pub use types::SCENARIO_BLOCKER;
pub use types::{
    DirectoryBuildPath, DotnetConfigProject, DotnetFactMap, DotnetFileFacts, DotnetProjectFacts,
    DotnetSolutionDiagnostic,
};

pub fn collect_dotnet_facts_with_sources(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> DotnetFactMap {
    collect_dotnet_facts_with_options(root, all_files, projects, sources, false)
}

pub(crate) fn collect_dotnet_facts_with_options<'a>(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    include_invocations: impl Into<InvocationDemand<'a>>,
) -> DotnetFactMap {
    collect_facts(
        root,
        all_files,
        projects,
        sources,
        include_invocations.into(),
        true,
        true,
    )
}

/// Discovery and graph construction use declarations and references. Symbol
/// queries additionally need member receivers; export checks need export facts.
pub(crate) fn collect_dotnet_discovery_facts(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> DotnetFactMap {
    collect_facts(
        root,
        all_files,
        projects,
        sources,
        InvocationDemand::None,
        false,
        false,
    )
}

fn collect_facts(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    demand: InvocationDemand<'_>,
    include_exports: bool,
    include_member_refs: bool,
) -> DotnetFactMap {
    #[cfg(any(test, feature = "test-support", feature = "test-instrumentation"))]
    test_support::record_fact_collection(root);
    if projects.is_empty() {
        return DotnetFactMap {
            invocations_collected: matches!(demand, InvocationDemand::All),
            ..Default::default()
        };
    }

    let route_scan::EvaluatedProjects {
        mut facts,
        mut uncertain_resolution_projects,
        project_by_file,
        cs_files,
    } = route_scan::evaluate_configured_projects(root, all_files, projects, sources);

    let mut parsed = demand.parse_files(&cs_files, &mut facts, |path, calls| {
        csharp::parse_csharp_file_with_sources(
            path,
            project_by_file.get(path).cloned(),
            sources,
            calls,
            include_exports,
            include_member_refs,
        )
    });
    parsed.sort_by(|a, b| a.0.cmp(&b.0));

    for (path, file) in parsed {
        match file {
            Some(mut file) => {
                if let Some(mut projects) = uncertain_resolution_projects.remove(&path) {
                    if let Some(owner) = &file.project {
                        projects.remove(owner);
                    }
                    file.uncertain_resolution_projects = projects;
                }
                index::index_file(&mut facts, file);
            }
            None => {
                facts.unread_files.insert(path);
            }
        }
    }

    csharp_attributes::resolve_project_attributes(&mut facts, all_files);
    facts
}

pub(super) fn normalize_path(path: &Path) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(path)
}

#[cfg(any(test, feature = "test-instrumentation"))]
pub mod inventory_counter;
#[cfg(any(test, feature = "test-support", feature = "test-instrumentation"))]
pub mod test_support;
#[cfg(any(test, feature = "test-support", feature = "test-instrumentation"))]
pub use test_support::parse_csharp_file_with_sources;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
