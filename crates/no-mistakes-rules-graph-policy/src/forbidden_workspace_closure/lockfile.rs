use super::{Dependency, PackageNode, RULE_ID};
use no_mistakes_core::codebase::lockfile::policy::{
    resolve_js_lockfile_format, FormatResolutionError, JsLockfileFormat,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::codebase::workspaces;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod bfs;
mod dependency_type;
mod importer_cache;
mod manager_nodes;
mod path_alias;
mod paths;
pub(super) use importer_cache::LockfileImporterCache;
use importer_cache::ParsedImporters;
use paths::absolute_lockfile_path;
pub(super) use paths::{base_root, normalize_importer_path};

pub(super) struct LockfileTarget<'a> {
    pub(super) base: &'a Path,
    pub(super) path: &'a Path,
    pub(super) format: Option<JsLockfileFormat>,
}

pub(super) fn lockfile_nodes(
    root: &Path,
    target: LockfileTarget<'_>,
    workspace: &workspaces::WorkspaceMap,
    manifest_nodes: &BTreeMap<String, PackageNode>,
    importer_cache: &LockfileImporterCache,
    request: (
        &[&str],
        &[String],
        &no_mistakes_core::codebase::ts_source::SourceStore,
    ),
) -> std::result::Result<BTreeMap<String, PackageNode>, String> {
    let LockfileTarget {
        base: lockfile_base,
        path: lockfile,
        format: explicit_format,
    } = target;
    let (dependency_types, start_packages, sources) = request;
    let basename = lockfile.file_name().and_then(|name| name.to_str());
    let format = match resolve_js_lockfile_format(basename, explicit_format) {
        Ok(format) => format,
        Err(FormatResolutionError::BinaryBunLock) => {
            return Err(format!(
                "{RULE_ID}: lockfile uses binary bun.lockb format, which cannot be parsed; migrate to text bun.lock"
            ));
        }
        Err(FormatResolutionError::Unsupported(name)) => {
            return Err(format!(
                "{RULE_ID}: lockfile format `{name}` is unsupported; supported basenames are pnpm-lock.yaml, package-lock.json, npm-shrinkwrap.json, yarn.lock, and bun.lock (or set options.lockfileFormat)"
            ));
        }
    };
    let dependency_types = dependency_type::validate(dependency_types)?;
    let lockfile_path = absolute_lockfile_path(root, lockfile_base, lockfile);
    let lockfile_root = lockfile_path.parent().unwrap_or(root);
    let rel_lockfile = relative_slash_path(root, &lockfile_path);
    let parsed = importer_cache.get_or_compute(&lockfile_path, format, || {
        let content = sources
            .read_path(&lockfile_path)
            .map_err(|error| error.to_string())?;
        importer_cache::parse_manager_importer_content(format, &content)
    });
    let parsed = parsed
        .as_ref()
        .as_ref()
        .map_err(|error| format!("{RULE_ID}: could not read lockfile {rel_lockfile}: {error}"))?;
    if format != JsLockfileFormat::Pnpm {
        return manager_nodes::build_manager_nodes(
            parsed,
            &rel_lockfile,
            lockfile_root,
            workspace,
            manifest_nodes,
            &dependency_types,
            start_packages,
        );
    }
    let importers = match parsed {
        ParsedImporters::Malformed
        | ParsedImporters::ManagerLoaded(_)
        | ParsedImporters::ManagerError(_) => {
            return Err(format!(
                "{RULE_ID}: lockfile {rel_lockfile} could not be parsed"
            ));
        }
        ParsedImporters::Loaded {
            env_prefix_valid: false,
            ..
        } => {
            return Err(format!(
                "{RULE_ID}: lockfile {rel_lockfile} has a non-env document before the project lockfile"
            ));
        }
        ParsedImporters::Loaded { by_path, .. } => by_path,
    };
    if importers.is_empty() {
        return Err(format!(
            "{RULE_ID}: lockfile {rel_lockfile} has no pnpm importers"
        ));
    }
    bfs::build_nodes(
        lockfile_root,
        importers,
        workspace,
        manifest_nodes,
        start_packages,
        |importer, package_by_dir, workspace_names, manifest_node| {
            lockfile_dependencies(
                lockfile_root,
                importer,
                package_by_dir,
                workspace_names,
                manifest_node,
                &dependency_types,
            )
        },
    )
}

fn lockfile_dependencies(
    lockfile_root: &Path,
    importer: &no_mistakes_core::codebase::lockfile::pnpm::PnpmImporter,
    package_by_dir: &BTreeMap<PathBuf, String>,
    workspace_names: &BTreeSet<String>,
    manifest_node: &PackageNode,
    dependency_types: &[dependency_type::LockfileDependencyType],
) -> Vec<Dependency> {
    let mut deps = Vec::new();
    for field in dependency_types {
        if let Some((field_name, entries)) = field.importer_entries(importer) {
            deps.extend(entries.iter().filter_map(|entry| {
                let manifest_field = manifest_node
                    .deps
                    .iter()
                    .find(|dep| dep.name == entry.alias)
                    .map(|dep| dep.field.as_str());
                if manifest_field.is_some_and(|manifest_field| manifest_field != field_name) {
                    return None;
                }
                let path_workspace_name = path_alias::resolve_workspace_path_dependency(
                    lockfile_root,
                    importer,
                    entry,
                    package_by_dir,
                );
                let workspace_name = path_workspace_name.clone().or_else(|| {
                    (entry.specifier.starts_with("workspace:")
                        && workspace_names.contains(&entry.alias))
                    .then(|| entry.alias.clone())
                });
                Some(Dependency {
                    name: entry.alias.clone(),
                    resolved_name: entry.resolution_name.clone().or(path_workspace_name),
                    workspace_name,
                    field: manifest_field.unwrap_or(field_name).to_string(),
                })
            }));
        } else {
            deps.extend(
                manifest_node
                    .deps
                    .iter()
                    .filter(|dep| dep.field == field.field())
                    .cloned(),
            );
        }
    }
    bfs::sort_and_dedup(&mut deps);
    deps
}
