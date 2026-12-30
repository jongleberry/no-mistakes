use no_mistakes_core::codebase::relative_path::relative_path_between;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::paths::is_portably_absolute_path;
use std::path::{Path, PathBuf};

const CONFIG_DIR: &str = "${configDir}";

/// The folder TypeScript resolves this config's `paths` targets from:
/// `baseUrl`, or else the folder of the config that defines `paths`.
pub(super) struct Anchor {
    pub(super) root: PathBuf,
    folder: PathBuf,
    pub(super) has_base_url: bool,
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
        (!is_portably_absolute_path(&relative)).then(|| RepoPath::slash_portable_display(&relative))
    }

    /// The repository path of the checked config's folder, or `None` outside the
    /// repository.
    pub(super) fn config_folder(&self) -> Option<String> {
        self.inside_repository(&self.config_dir)
    }

    /// The repository path of the folder that targets start from, or `None`
    /// outside the repository.
    pub(super) fn targets_folder(&self) -> Option<String> {
        self.inside_repository(&self.folder)
    }

    /// One repository path written relative to another.
    pub(super) fn relative(&self, from: &str, to: &str) -> String {
        let absolute = |repo_path: &str| normalize_path(&self.root.join(repo_path));
        relative_path_between(&absolute(from), &absolute(to))
    }

    /// Whether a repository path is a folder on disk below the repository root.
    /// The root itself always exists, so it says nothing about a mapping.
    pub(super) fn has_folder(&self, repo_path: &str) -> bool {
        let path = normalize_path(&self.root.join(repo_path));
        path != self.root && path.starts_with(&self.root) && path.is_dir()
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
