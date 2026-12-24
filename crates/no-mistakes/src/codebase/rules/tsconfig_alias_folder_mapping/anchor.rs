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
        let folder = match &config.base_url {
            Some(base_url) => expand_base_url(base_url, &config_dir),
            None => normalize_path(&config.paths_dir),
        };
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
        self.in_repository(&normalize_path(&self.folder.join(target)))
    }

    /// The repository path of the checked tsconfig's folder, or `None` outside
    /// the repository.
    pub(super) fn config_folder(&self) -> Option<String> {
        self.in_repository(&self.config_dir)
    }

    fn in_repository(&self, path: &Path) -> Option<String> {
        let relative = PathBuf::from(relative_slash_path(&self.root, path));
        (!is_portably_absolute_path(&relative)).then(|| RepoPath::slash_portable_display(&relative))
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

/// The config loader joins `baseUrl` to its folder without expanding `${configDir}`.
fn expand_base_url(base_url: &Path, config_dir: &Path) -> PathBuf {
    let mut parts = base_url.components();
    if parts.any(|part| part.as_os_str() == CONFIG_DIR) {
        normalize_path(&config_dir.join(parts.as_path()))
    } else {
        base_url.to_path_buf()
    }
}
