//! The files that a directive names and that only Git hides.
use crate::codebase::ts_source::SkipDirMatcher;
use git2::Repository;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) struct IgnoredFiles<'a> {
    root: &'a Path,
    packages: &'a [PathBuf],
    skipped: SkipDirMatcher,
    /// Opened for the first file that is there. Many files can import one.
    repository: Option<Option<(Repository, PathBuf)>>,
    known: BTreeMap<PathBuf, bool>,
}

impl<'a> IgnoredFiles<'a> {
    pub(super) fn new(root: &'a Path, packages: &'a [PathBuf]) -> Self {
        Self {
            root,
            packages,
            skipped: SkipDirMatcher::from_slice(&[]),
            repository: None,
            known: BTreeMap::new(),
        }
    }

    /// Whether `path` would be read if Git did not ignore it. A file outside the
    /// listed packages or in a skipped folder would still not be.
    pub(super) fn contains(&mut self, path: &Path) -> bool {
        if let Some(known) = self.known.get(path) {
            return *known;
        }
        let ignored = self
            .packages
            .iter()
            .any(|package| path.starts_with(package))
            && !self.skipped.matches(self.root, path, true)
            && path.is_file()
            && self.git_ignores(path);
        self.known.insert(path.to_path_buf(), ignored);
        ignored
    }

    fn git_ignores(&mut self, path: &Path) -> bool {
        let root = self.root;
        let repository = self.repository.get_or_insert_with(|| open(root));
        let Some((repository, below)) = repository else {
            return false;
        };
        path.strip_prefix(root).is_ok_and(|path| {
            repository
                .is_path_ignored(below.join(path))
                .unwrap_or(false)
        })
    }
}

/// The repository of `root`, and the path of `root` in it.
fn open(root: &Path) -> Option<(Repository, PathBuf)> {
    let repository = Repository::discover(root).ok()?;
    let folder = repository.workdir()?.canonicalize().ok()?;
    let below = root.canonicalize().ok()?;
    let below = below.strip_prefix(folder).ok()?.to_path_buf();
    Some((repository, below))
}
