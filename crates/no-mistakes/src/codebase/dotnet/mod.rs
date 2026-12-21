mod central_packages;
mod config;
mod csharp;
mod csharp_attributes;
mod csharp_declarations;
pub(crate) mod csharp_http;
pub(crate) mod csharp_invocations;
mod csharp_member_refs;
mod csharp_namespaces;
mod dependency_diff;
mod dependency_fingerprint;
mod msbuild_paths;
mod project;
mod project_index;
mod project_items;
mod project_static;
mod types;
use crate::fx::{fx_map, FxHashMap};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) use central_packages::central_package_imports;
pub use config::MALFORMED_SLNX_PREFIX;
pub(crate) use config::{
    configured_projects, configured_projects_with_diagnostics, is_dotnet_lockfile,
    is_solution_path, parse_solution_projects_for_path,
};
use csharp::parse_csharp_file_with_sources;
pub(crate) use dependency_diff::{
    dependency_only_central_packages_change, dependency_only_lockfile_change,
    dependency_only_project_change, DotnetDependencyDiagnostic,
};
use project::parse_project;
pub(crate) use project_index::configured_source_files;
use project_index::project_index;
pub(crate) use types::{
    DirectoryBuildPath, DotnetConfigProject, DotnetConfiguredProjects, DotnetFactMap,
    DotnetFileFacts, DotnetProjectFacts, DotnetSolutionDiagnostic,
};

pub(crate) fn collect_dotnet_facts(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
) -> DotnetFactMap {
    collect_dotnet_facts_with_sources(root, all_files, projects, None)
}

pub(crate) fn collect_dotnet_facts_with_sources(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> DotnetFactMap {
    collect_dotnet_facts_with_options(root, all_files, projects, sources, false)
}

pub(crate) fn collect_dotnet_facts_with_options(
    root: &Path,
    all_files: &[PathBuf],
    projects: &[DotnetConfigProject],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    include_invocations: bool,
) -> DotnetFactMap {
    #[cfg(any(test, feature = "test-instrumentation"))]
    test_support::record_fact_collection(root);
    if projects.is_empty() {
        return DotnetFactMap { invocations_collected: include_invocations, ..Default::default() };
    }

    let inventory_set = project::build_inventory_set(root, all_files);
    let project_facts: Vec<(Option<DotnetProjectFacts>, Vec<String>)> = projects
        .par_iter()
        .map(|project| parse_project(root, all_files, &inventory_set, project, sources))
        .collect();

    let mut facts = DotnetFactMap { invocations_collected: include_invocations, ..Default::default() };
    for (project, warnings) in project_facts {
        facts.warnings.extend(warnings);
        if let Some(project) = project {
            facts.projects.insert(project.project_path.clone(), project);
        }
    }
    let mut uncertain_resolution_projects: FxHashMap<PathBuf, BTreeSet<PathBuf>> = fx_map();
    for project in facts.projects.values() {
        facts.files_by_project.entry(project.project_path.clone()).or_default().extend(project.compile_files.iter().cloned());
        for file in &project.uncertain_removed_files {
            uncertain_resolution_projects.entry(file.clone()).or_default().insert(project.project_path.clone());
        }
    }

    let project_by_file = project_index(&facts.projects);
    let cs_files: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("cs"))
        .filter(|path| project_by_file.contains_key(*path))
        .cloned()
        .collect();

    let mut parsed: Vec<(PathBuf, Option<DotnetFileFacts>)> = cs_files
        .par_iter()
        .map(|path| (path.clone(), parse_csharp_file_with_sources(path, project_by_file.get(path).cloned(), sources, include_invocations)))
        .collect();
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
                index_file(&mut facts, file);
            }
            None => {
                facts.unread_files.insert(path);
            }
        }
    }

    csharp_attributes::resolve_project_attributes(&mut facts);
    facts
}

fn index_file(facts: &mut DotnetFactMap, file: DotnetFileFacts) {
    if let Some(project) = &file.project {
        facts
            .files_by_project
            .entry(project.clone())
            .or_default()
            .insert(file.path.clone());
    }
    for namespace in &file.namespaces {
        facts
            .files_by_namespace
            .entry(namespace.clone())
            .or_default()
            .insert(file.path.clone());
    }
    let kinds = &file.declaration_kinds;
    for (index, declaration) in file.declarations.iter().enumerate() {
        let kind = kinds.get(index).copied().unwrap_or("declaration");
        insert_decl(&mut facts.symbol_declarations, &file, declaration);
        if kinds.is_empty()
            || matches!(kind, "class" | "struct" | "interface" | "enum" | "delegate")
        {
            insert_decl(&mut facts.declarations, &file, declaration);
        }
    }
    for method in &file.methods {
        facts
            .methods
            .entry(method.clone())
            .or_default()
            .insert(file.path.clone());
    }
    facts.files.insert(file.path.clone(), file);
}

fn insert_decl(
    map: &mut std::collections::HashMap<String, BTreeSet<PathBuf>>,
    file: &DotnetFileFacts,
    declaration: &str,
) {
    map.entry(declaration.to_string())
        .or_default()
        .insert(file.path.clone());
    for namespace in &file.namespaces {
        map.entry(format!("{namespace}.{declaration}"))
            .or_default()
            .insert(file.path.clone());
    }
}

pub(super) fn normalize_path(path: &Path) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(path)
}

pub(crate) fn resolve_msbuild_path(base: &Path, raw: &str) -> PathBuf {
    let slash = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(raw));
    let slash_path = Path::new(&slash);
    if slash_path.is_absolute() {
        return normalize_path(slash_path);
    }
    normalize_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
        base, &slash,
    ))
}

#[cfg(any(test, feature = "test-instrumentation"))]
pub mod inventory_counter;
#[cfg(any(test, feature = "test-instrumentation"))]
pub mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
