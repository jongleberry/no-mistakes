pub use ecosystem::{
    parse_cargo_dependencies, CargoDependencies, CargoRecord, CargoUnusedPatch, GoModLocalReplaces,
};
pub mod bun;
mod ecosystem;
mod js_resolution;
#[doc(hidden)]
pub mod keyed_diff;
mod manager;
pub mod npm;
pub mod pnpm;
#[doc(hidden)]
pub mod pnpm_alias;
pub mod policy;
mod revisions;
pub mod validate;
pub mod yarn;

pub use manager::{
    binary_lockfile_warning, detect_manager, detect_planning_manager, is_binary_lockfile,
    PackageManager, LOCKFILE_BASENAMES,
};
pub use pnpm::{parse_importers, PnpmImporter, PnpmImporterDependency};
pub use revisions::{
    detect_lockfiles_at_refs, detect_worktree_lockfiles, git_lockfile_path, git_ref_exists,
    git_show_file,
};
pub use validate::{packages_for_diff, packages_for_optional_diff};

/// Returns local directory targets from `replace` directives in a `go.mod` file.
/// Returns `None` when the `go.mod` syntax is invalid.
pub fn parse_gomod_local_replaces(content: &str) -> Option<GoModLocalReplaces> {
    ecosystem::parse_gomod_local_replaces_checked(content).ok()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod validation_fixtures;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolutionKind {
    Registry,
    Workspace,
    Tarball,
    Git,
    Directory,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPackage {
    pub name: String,
    pub version: String,
    pub fingerprint: String,
    pub kind: ResolutionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LockfileDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

impl LockfileDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }

    pub fn all_changed_names(&self) -> impl Iterator<Item = &str> {
        self.added
            .iter()
            .chain(self.removed.iter())
            .chain(self.changed.iter())
            .map(|s| s.as_str())
    }
}

pub fn read_worktree_lockfile(path: &std::path::Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

/// Legacy best-effort extraction. Use `packages_for_diff` to distinguish invalid input.
pub fn parse_lockfile(manager: PackageManager, content: &str) -> Vec<ResolvedPackage> {
    match manager {
        PackageManager::Npm => npm::parse(content),
        PackageManager::Pnpm => pnpm::parse(content),
        PackageManager::Yarn => yarn::parse(content),
        PackageManager::Bun => bun::parse(content),
        PackageManager::Poetry => ecosystem::parse_toml(ecosystem::TomlKind::Poetry, content),
        PackageManager::Uv => ecosystem::parse_toml(ecosystem::TomlKind::Uv, content),
        PackageManager::Pipfile => ecosystem::parse_pipfile(content),
        PackageManager::Go => ecosystem::parse_gomod(content),
        PackageManager::Cargo => ecosystem::parse_toml(ecosystem::TomlKind::Cargo, content),
        PackageManager::Gemfile => ecosystem::parse_gemfile(content),
        PackageManager::Composer => ecosystem::parse_composer(content),
        PackageManager::Swift => ecosystem::parse_swift(content),
        PackageManager::Nuget => ecosystem::parse_nuget(content),
    }
}

pub fn diff(old: &[ResolvedPackage], new: &[ResolvedPackage]) -> LockfileDiff {
    let changes = keyed_diff::diff_packages(old, new);
    LockfileDiff {
        added: changes.added,
        removed: changes.removed,
        changed: changes.changed,
    }
}
