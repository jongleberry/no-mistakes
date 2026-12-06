use super::plan::relative_path;
use super::prepared_plan::revisions::RevisionSources;
use super::Warning;
use no_mistakes::codebase::ts_source::SourceStore;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod classify;
use classify::{classify_change, PackageManifestChange};
mod scope;

#[derive(Clone, Default)]
pub(crate) struct PackageManifestAnalysis {
    /// Dependency names paired with the changed manifest that declared them.
    /// A package name alone is not a sound seed in a monorepo: two workspaces
    /// can both depend on it while only one declaration changed.
    pub(crate) changed_packages: Vec<(String, String, PathBuf)>,
    pub(crate) warnings: Vec<Warning>,
    pub(crate) fallback_triggered: bool,
    broad_trigger_exclusions: HashSet<PathBuf>,
    handled_files: HashSet<PathBuf>,
}

impl PackageManifestAnalysis {
    pub(crate) fn excludes_broad_trigger(&self, path: &Path) -> bool {
        self.broad_trigger_exclusions.contains(path)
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
        .filter(|path| workspace_scope.contains(path))
    {
        let file = relative_path(root, manifest);
        let before = match read_manifest_before(revisions, manifest, &file) {
            Ok(before) => before,
            Err(message) => {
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
        let after = match read_manifest_after(revisions, manifest, &file) {
            Ok(after) => after,
            Err(message) => {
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
        match classify_change(&before, &after) {
            Ok(PackageManifestChange::DependencyOnly(packages)) => {
                analysis.broad_trigger_exclusions.insert(manifest.clone());
                analysis.handled_files.insert(manifest.clone());
                analysis.changed_packages.extend(
                    packages
                        .into_iter()
                        .map(|package| (package, file.clone(), manifest.clone())),
                );
            }
            Ok(PackageManifestChange::FormattingOnly) => {
                analysis.broad_trigger_exclusions.insert(manifest.clone());
                analysis.handled_files.insert(manifest.clone());
            }
            Ok(PackageManifestChange::Broad) => {}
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
    analysis
        .broad_trigger_exclusions
        .insert(manifest.to_path_buf());
    analysis.handled_files.insert(manifest.to_path_buf());
    analysis.warnings.push(Warning {
        r#type: r#type.to_string(),
        message,
        file: file.to_string(),
        line: None,
    });
    analysis.fallback_triggered = true;
}

fn read_manifest_before(
    revisions: &RevisionSources,
    manifest: &Path,
    file: &str,
) -> Result<Arc<str>, String> {
    let Some(base) = revisions.base_name() else {
        return Err(format!(
            "Could not determine old content of `{file}`. Provide `--base` to enable targeted package dependency analysis; full-suite selection requires global fallback opt-in."
        ));
    };
    if let Some(before) = revisions.read_base(manifest) {
        return Ok(before);
    }
    if revisions.base_ref_exists() {
        return Ok(Arc::from("{}"));
    }
    Err(format!(
        "Could not read `{file}` at base ref `{base}`; full-suite selection requires global fallback opt-in"
    ))
}

fn read_manifest_after(
    revisions: &RevisionSources,
    manifest: &Path,
    file: &str,
) -> Result<Arc<str>, String> {
    if let Some(after) = revisions.read_after(manifest) {
        return Ok(after);
    }
    if revisions.is_diff_only() {
        return Err(format!(
            "Could not determine new content in diff-only mode. Provide `--head` to enable targeted package dependency analysis for `{file}`; full-suite selection requires global fallback opt-in"
        ));
    }
    if let Some(head) = revisions.head_name() {
        if !revisions.head_ref_exists() {
            return Err(format!(
                "Could not read `{file}` at head ref `{head}`; full-suite selection requires global fallback opt-in"
            ));
        }
    }
    Ok(Arc::from("{}"))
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
