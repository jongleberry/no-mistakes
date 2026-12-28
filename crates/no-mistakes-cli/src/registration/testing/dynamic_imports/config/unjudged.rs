//! The tests of a Jest config with setup files that is reported as unread. Their mocks are
//! not known, so only the config is reported. Without that finding, the tests are judged.

use super::discovery::{ConfigFile, Runner};
use super::{build_globset, jest_projects, ConfigSetupData, TestFilter};
use anyhow::Result;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::integration_tests::types::JestMatchers;
use std::path::{Path, PathBuf};

pub(super) enum Unjudged {
    Anywhere,
    Folder(PathBuf),
    Named(TestFilter),
}

impl Unjudged {
    pub(super) fn of(matchers: &JestMatchers) -> Result<Self> {
        let is_setup = |key: &str| key.starts_with("setupFiles");
        Ok(match &matchers.folder {
            _ if matchers.unread.iter().all(|unread| is_setup(unread.key)) => {
                Self::Named(jest_projects::filter(matchers)?)
            }
            Some(folder) => Self::Folder(folder.clone()),
            None => Self::Anywhere,
        })
    }

    pub(super) fn may_name(&self, file: &Path, rel: &str) -> bool {
        match self {
            Self::Anywhere => true,
            Self::Folder(folder) => file.starts_with(folder),
            Self::Named(filter) => filter.is_match(rel),
        }
    }

    /// The setup files for these tests: those that were read, and those that the text of
    /// the config at `path` shows.
    pub(super) fn judge(
        self,
        root: &Path,
        path: &Path,
        read: &[PathBuf],
        visible_files: &no_mistakes_core::fx::PathSet,
        sources: &SourceStore,
    ) -> Result<Vec<ConfigSetupData>> {
        let file = ConfigFile {
            path: path.to_path_buf(),
            runner: Runner::Jest,
        };
        let mut data = super::precompute_setup_data_from_config_files_from_visible(
            root,
            &[file],
            visible_files,
            sources,
            None,
        )?;
        for data in &mut data {
            for setup in read.iter().filter(|setup| visible_files.contains(*setup)) {
                if !data.setup_files.contains(setup) {
                    data.setup_files.push(setup.clone());
                }
            }
            match &self {
                Self::Anywhere => {}
                Self::Folder(folder) if !folder.starts_with(root) || folder == root => {}
                Self::Folder(folder) => {
                    let rel = relative_slash_path(root, folder);
                    let inside = format!(
                        "{}/**",
                        no_mistakes_core::codebase::test_discovery::literal_path_glob(&rel)
                    );
                    data.filter.required = Some(build_globset(&[inside])?);
                }
                Self::Named(filter) => data.filter = filter.clone(),
            }
        }
        Ok(data)
    }
}
