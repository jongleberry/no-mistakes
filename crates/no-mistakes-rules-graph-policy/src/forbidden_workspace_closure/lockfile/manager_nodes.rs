use super::super::alias;
use super::super::{Dependency, PackageNode, RULE_ID};
use super::bfs;
use super::dependency_type::LockfileDependencyType;
use super::importer_cache::ParsedImporters;
use super::paths::normalize_importer_path;
use no_mistakes_core::codebase::lockfile::policy::{
    ImporterParseError, WorkspaceImporter, WorkspaceImporterDep,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::workspaces;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn build_manager_nodes(
    parsed: &ParsedImporters,
    rel_lockfile: &str,
    lockfile_root: &Path,
    workspace: &workspaces::WorkspaceMap,
    manifest_nodes: &BTreeMap<String, PackageNode>,
    dependency_types: &[LockfileDependencyType],
    start_packages: &[String],
) -> Result<BTreeMap<String, PackageNode>, String> {
    let importers = match parsed {
        ParsedImporters::ManagerLoaded(map) => map,
        ParsedImporters::ManagerError(ImporterParseError::Malformed(detail)) => {
            return Err(format!(
                "{RULE_ID}: lockfile {rel_lockfile} could not be parsed: {detail}"
            ));
        }
        ParsedImporters::ManagerError(ImporterParseError::UnsupportedVersion(detail)) => {
            return Err(format!("{RULE_ID}: lockfile {rel_lockfile} {detail}"));
        }
        ParsedImporters::ManagerError(ImporterParseError::NoImporters(detail)) => {
            return Err(format!("{RULE_ID}: lockfile {rel_lockfile} {detail}"));
        }
        ParsedImporters::Malformed | ParsedImporters::Loaded { .. } => {
            return Err(format!(
                "{RULE_ID}: lockfile {rel_lockfile} could not be parsed"
            ));
        }
    };
    bfs::build_nodes(
        lockfile_root,
        importers,
        workspace,
        manifest_nodes,
        start_packages,
        |importer, package_by_dir, workspace_names, manifest_node| {
            importer_dependencies(
                lockfile_root,
                importer,
                package_by_dir,
                workspace_names,
                manifest_node,
                dependency_types,
            )
        },
    )
}

fn importer_dependencies(
    lockfile_root: &Path,
    importer: &WorkspaceImporter,
    package_by_dir: &BTreeMap<PathBuf, String>,
    workspace_names: &BTreeSet<String>,
    manifest_node: &PackageNode,
    dependency_types: &[LockfileDependencyType],
) -> Vec<Dependency> {
    let mut deps = Vec::new();
    for field in dependency_types {
        let field_name = field.field();
        let Some(entries) = entries_for_field(importer, *field) else {
            deps.extend(
                manifest_node
                    .deps
                    .iter()
                    .filter(|dep| dep.field == field_name)
                    .cloned(),
            );
            continue;
        };
        for entry in entries {
            let manifest_field = manifest_node
                .deps
                .iter()
                .find(|dep| dep.name == entry.alias)
                .map(|dep| dep.field.as_str());
            if manifest_field.is_some_and(|declared| declared != field_name) {
                continue;
            }
            if importer.merged_manifest_fields
                && manifest_field.is_none()
                && field_name != "dependencies"
            {
                continue;
            }
            let workspace_name = resolve_workspace_name(
                lockfile_root,
                importer,
                entry,
                package_by_dir,
                workspace_names,
            );
            let resolved_name = entry
                .resolution_name
                .clone()
                .or_else(|| workspace_name.clone());
            deps.push(Dependency {
                name: entry.alias.clone(),
                resolved_name,
                workspace_name,
                field: manifest_field.unwrap_or(field_name).to_owned(),
            });
        }
    }
    bfs::sort_and_dedup(&mut deps);
    deps
}

fn entries_for_field(
    importer: &WorkspaceImporter,
    field: LockfileDependencyType,
) -> Option<&[WorkspaceImporterDep]> {
    if importer.merged_manifest_fields {
        return match field {
            LockfileDependencyType::PeerDependencies => importer.peer_dependencies.as_deref(),
            LockfileDependencyType::OptionalDependencies => {
                Some(importer.optional_dependencies.as_slice())
            }
            _ => Some(importer.dependencies.as_slice()),
        };
    }
    match field {
        LockfileDependencyType::Dependencies => Some(importer.dependencies.as_slice()),
        LockfileDependencyType::DevDependencies => Some(importer.dev_dependencies.as_slice()),
        LockfileDependencyType::OptionalDependencies => {
            Some(importer.optional_dependencies.as_slice())
        }
        LockfileDependencyType::PeerDependencies => importer.peer_dependencies.as_deref(),
    }
}

fn resolve_workspace_name(
    lockfile_root: &Path,
    importer: &WorkspaceImporter,
    entry: &WorkspaceImporterDep,
    package_by_dir: &BTreeMap<PathBuf, String>,
    workspace_names: &BTreeSet<String>,
) -> Option<String> {
    if let Some(ws_path) = &entry.resolved_workspace_path {
        let target_dir = normalize_path(&lockfile_root.join(ws_path));
        if let Some(name) = package_by_dir.get(&target_dir) {
            return Some(name.clone());
        }
    }
    if let Some(rel_path) = alias::workspace_path_specifier(&entry.specifier).or_else(|| {
        entry
            .specifier
            .strip_prefix("file:")
            .or_else(|| entry.specifier.strip_prefix("link:"))
            .filter(|path| !path.is_empty() && !path.starts_with('/') && !path.contains("://"))
    }) {
        let importer_dir = if normalize_importer_path(&importer.path) == "." {
            lockfile_root.to_path_buf()
        } else {
            lockfile_root.join(&importer.path)
        };
        let target_dir = normalize_path(&importer_dir.join(rel_path));
        if let Some(name) = package_by_dir.get(&target_dir) {
            return Some(name.clone());
        }
    }
    if entry.specifier.starts_with("workspace:") {
        if let Some(name) = entry
            .resolution_name
            .as_deref()
            .filter(|name| workspace_names.contains(*name))
        {
            return Some(name.to_owned());
        }
        if workspace_names.contains(&entry.alias) {
            return Some(entry.alias.clone());
        }
    }
    None
}
