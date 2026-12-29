use super::plan::relative_path;
use super::prepared_plan::revisions::RevisionSources;
use super::Warning;
use no_mistakes::codebase::ts_source::SourceStore;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod classify;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use classify::classify_change;
use classify::PackageManifestChange;
mod revisions;
use revisions::{read_manifest_after, read_manifest_before};
mod resolution;
mod scope;

#[derive(Clone, Default)]
pub(crate) struct PackageManifestAnalysis {
    // Only directory changes need the graph's importer selections after graph construction.
    pub(in crate::tests) directory_cache:
        Option<std::sync::Arc<crate::codebase::ts_resolver::ImportResolutionCache>>,
    resolution_seeds: Vec<super::prepared_plan::LockfileChangedPackage>,
    /// Dependency names paired with the changed manifest that declared them.
    /// A package name alone is not a sound seed in a monorepo: two workspaces
    /// can both depend on it while only one declaration changed.
    pub(crate) changed_packages: Vec<(String, String, PathBuf)>,
    pub(crate) warnings: Vec<Warning>,
    fallback_trigger: Option<(String, PathBuf)>,
    pub(super) changed_test_scripts: HashSet<String>,
    handled_files: HashSet<PathBuf>,
}

impl PackageManifestAnalysis {
    pub(crate) fn fallback_trigger(&self) -> Option<&(String, PathBuf)> {
        self.fallback_trigger.as_ref()
    }

    pub(crate) fn handles(&self, path: &Path) -> bool {
        self.handled_files.contains(path)
    }
}

pub(crate) fn analyze_package_manifest_changes(
    root: &Path,
    changed_files: &[PathBuf],
    revisions: &RevisionSources,
    workspace_map: &no_mistakes::codebase::workspaces::WorkspaceMap,
    sources: &SourceStore,
) -> PackageManifestAnalysis {
    let mut analysis = PackageManifestAnalysis::default();
    let workspace_scope = scope::WorkspaceManifestScope::prepare(root, workspace_map, sources);
    for manifest in changed_files
        .iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("package.json"))
    {
        let file = relative_path(root, manifest);
        let before = read_manifest_before(revisions, manifest, &file);
        let after = read_manifest_after(revisions, manifest, &file);
        let workspace = workspace_scope.contains(manifest);
        let ((before, before_absent), (after, after_absent)) = match (before, after) {
            (Ok(before), Ok(after)) => (before, after),
            _ if !workspace => {
                // A path-only request cannot rule out a removed directory entry.
                analysis.seed_directory(manifest, &file);
                continue;
            }
            (Err(message), _) | (_, Err(message)) => {
                diagnose(
                    &mut analysis,
                    manifest,
                    &file,
                    "package-manifest-no-baseline",
                    message,
                );
                continue;
            }
        };
        let (before, after) = analysis.parse_manifests(&file, &before, &after, workspace);
        if !workspace {
            use crate::codebase::ts_resolver::directory_package_main;
            if directory_package_main(&before) != directory_package_main(&after) {
                analysis.seed_directory(manifest, &file);
            }
            continue;
        }
        match classify::classify_parsed(before, after) {
            Ok(PackageManifestChange::DependencyOnly(packages)) => {
                analysis.handled_files.insert(manifest.clone());
                analysis.changed_packages.extend(
                    packages
                        .into_iter()
                        .map(|package| (package, file.clone(), manifest.clone())),
                );
            }
            Ok(PackageManifestChange::FormattingOnly) => {
                analysis.handled_files.insert(manifest.clone());
            }
            Ok(PackageManifestChange::Resolution { previous_name, main_only }) if !before_absent && !after_absent => {
                let package = manifest.parent().and_then(|dir| workspace_map.package_by_dir(dir));
                if main_only {
                    // Directory imports still consult main even when package imports use exports.
                    analysis.seed_directory(manifest, &file);
                    if package.is_some_and(|pkg| classify::uses_root_export(pkg, revisions)) {
                        continue;
                    }
                }
                // Imports left on the old name can still be traced as module nodes.
                if let Some(name) = previous_name {
                    analysis.seed_consumers(&name, &file);
                }
                if let Some(package) = package {
                    analysis.seed_consumers(&package.name, &file);
                }
                // The current graph cannot show consumers that lost their old resolution.
                // Keep ordinary broad triggers and direct manifest imports eligible.
                let message = format!(
                    "Package resolution changed in `{file}`. Tests importing affected packages may be missing. Enable global configuration fallback to run all tests."
                );
                analysis.fallback_trigger.get_or_insert_with(|| {
                    (message.clone(), manifest.clone())
                });
                analysis.warnings.push(Warning {
                    r#type: "package-resolution-changed".into(),
                    message,
                    file,
                    line: None,
                });
            }
            Ok(PackageManifestChange::Broad | PackageManifestChange::Resolution { .. }) => {
                if (before_absent || after_absent) && analysis.fallback_trigger.is_none() {
                    analysis.fallback_trigger = Some((
                        format!(
                            "Workspace manifest `{file}` was added or deleted; falling back to all tests"
                        ),
                        manifest.clone(),
                    ));
                }
            }
            Err(()) => diagnose(
                &mut analysis,
                manifest,
                &file,
                "package-manifest-malformed",
                format!("`{file}` is malformed at a compared revision; full-suite selection requires global fallback opt-in"),
            ),
        }
    }
    analysis
}

fn diagnose(
    analysis: &mut PackageManifestAnalysis,
    manifest: &Path,
    file: &str,
    r#type: &str,
    message: String,
) {
    analysis.handled_files.insert(manifest.to_path_buf());
    if analysis.fallback_trigger.is_none() {
        analysis.fallback_trigger = Some((message.clone(), manifest.to_path_buf()));
    }
    analysis.warnings.push(Warning {
        r#type: r#type.to_string(),
        message,
        file: file.to_string(),
        line: None,
    });
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "package_manifest_changes/workspace_scope_tests.rs"]
mod workspace_scope_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "package_manifest_changes/pnpm_installation_sections_tests.rs"]
mod pnpm_installation_sections_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "package_manifest_changes/pnpm_traceability_tests.rs"]
mod pnpm_traceability_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "package_manifest_changes/workflow_devdeps_tests.rs"]
mod workflow_devdeps_tests;

#[cfg(test)]
#[path = "package_manifest_changes/dependency_baseline_incomplete_tests.rs"]
mod dependency_baseline_incomplete_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "package_manifest_changes/dependency_baseline_dotnet_tests.rs"]
mod dependency_baseline_dotnet_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "package_manifest_changes/dependency_baseline_swift_tests.rs"]
mod dependency_baseline_swift_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "package_manifest_changes_tests.rs"]
mod tests;
