use super::Config;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FilesystemConfig {
    #[serde(default)]
    pub skip_directories: Vec<String>,
    #[serde(default)]
    pub follow_build_output: bool,
    /// The entries of `skip_directories` that only `.gitignore` added.
    #[serde(skip)]
    pub gitignore_directories: Vec<String>,
}

impl FilesystemConfig {
    /// `skip_directories` as the user configured them.
    pub fn configured_skip_directories(&self) -> Vec<String> {
        self.skip_directories
            .iter()
            .filter(|entry| !self.gitignore_directories.contains(entry))
            .cloned()
            .collect()
    }
}

impl Config {
    pub fn augment_from_gitignore(&mut self, root: &Path) {
        let Ok(content) =
            std::fs::read_to_string(crate::config::resolve(root, Path::new(".gitignore")))
        else {
            return;
        };

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with('#')
                || trimmed.starts_with('!')
                || trimmed.contains('/')
                || trimmed.contains('*')
                || trimmed.contains('?')
                || trimmed.contains('[')
            {
                continue;
            }

            let directory = trimmed.to_string();
            if !self.filesystem.skip_directories.contains(&directory) {
                self.filesystem.skip_directories.push(directory.clone());
                self.filesystem.gitignore_directories.push(directory);
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod filesystem_tests;
