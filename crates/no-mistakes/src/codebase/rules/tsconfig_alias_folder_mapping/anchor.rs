use super::build_path;
use crate::codebase::relative_path::relative_path_between;
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::{is_portably_absolute_path, relative_slash_path};
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

const CONFIG_DIR: &str = "${configDir}";

/// The folder TypeScript resolves this config's `paths` targets from:
/// `baseUrl`, or else the folder of the config that defines `paths`.
pub(super) struct Anchor {
    pub(super) root: PathBuf,
    folder: PathBuf,
    has_base_url: bool,
    config_dir: PathBuf,
}

impl Anchor {
    pub(super) fn new(root: &Path, config: &TsConfig) -> Self {
        let config_dir = normalize_path(&config.dir);
        let folder = normalize_path(config.base_url.as_ref().unwrap_or(&config.paths_dir));
        Self {
            root: normalize_path(root),
            folder,
            has_base_url: config.base_url.is_some(),
            config_dir,
        }
    }

    /// The repository path a target names, or `None` outside the repository.
    pub(super) fn repo_path(&self, target: &str) -> Option<String> {
        // `${configDir}` is the loaded config's folder, even in inherited `paths`.
        let target = RepoPath::expand_native_dir_placeholder(target, CONFIG_DIR, &self.config_dir);
        self.inside_repository(&normalize_path(&self.folder.join(target)))
    }

    fn inside_repository(&self, path: &Path) -> Option<String> {
        let relative = PathBuf::from(relative_slash_path(&self.root, path));
        (!is_portably_absolute_path(&relative))
            .then(|| RepoPath::slash_portable_display(&relative))
    }

    /// What `base_dir` names when read from the folder of a nested checked
    /// config. `None` in the repository root, and when `base_dir` already names
    /// that folder or one inside it.
    pub(super) fn base_dir_from_config(&self, base_dir: &str) -> Option<String> {
        let folder = self.inside_repository(&self.config_dir)?;
        let folder = build_path(&[&folder]);
        let base_dir = build_path(&[base_dir]);
        let written_from_root = Path::new(&base_dir).starts_with(&folder);
        (!folder.is_empty() && !written_from_root).then(|| build_path(&[&folder, &base_dir]))
    }

    /// How a repository path must be written as a target in this config.
    pub(super) fn spelling(&self, repo_path: &str) -> String {
        let path = normalize_path(&self.root.join(repo_path));
        let relative = relative_path_between(&self.folder, &path);
        // Without `baseUrl`, TypeScript requires a leading `./` or `../`.
        if self.has_base_url || matches!(relative.split('/').next(), Some("." | "..")) {
            relative
        } else {
            format!("./{relative}")
        }
    }
}
