use crate::tests::PlanArgs;
use dashmap::DashMap;
use no_mistakes::codebase::ts_source::SourceStore;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use git::{find_git_root, git_ref_exists, git_show_file, HistoricalShowOutcome};

mod git;

type HistoricalSourceSlots = DashMap<(String, String), Arc<OnceLock<HistoricalShowOutcome>>>;
type RevisionExistenceSlots = DashMap<String, Arc<OnceLock<bool>>>;

#[doc(hidden)]
#[derive(Clone)]
pub enum RevisionRead {
    Present(Arc<str>),
    Absent,
    MissingRef,
    Failed,
}

impl RevisionRead {
    pub(super) fn into_source(self) -> Option<Arc<str>> {
        match self {
            Self::Present(source) => Some(source),
            Self::Absent | Self::MissingRef | Self::Failed => None,
        }
    }
}

/// Request-scoped projection of the working tree and requested Git revisions.
///
/// Semantic dependency analyzers borrow this projection instead of independently
/// probing Git or opening files. This keeps both successful and failed
/// working-tree reads in the prepared request's `SourceStore`, while historical
/// reads are memoized by revision and repository-relative path.
#[doc(hidden)]
pub struct RevisionSources {
    root: PathBuf,
    git_root: OnceLock<PathBuf>,
    base: Option<String>,
    head: Option<String>,
    diff_only: bool,
    sources: Arc<SourceStore>,
    historical: HistoricalSourceSlots,
    existence: RevisionExistenceSlots,
    #[cfg(test)]
    ref_probe_count: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    git_root_probe_count: std::sync::atomic::AtomicUsize,
}

impl RevisionSources {
    pub(crate) fn prepare(root: &Path, args: &PlanArgs, sources: Arc<SourceStore>) -> Self {
        Self {
            root: root.to_path_buf(),
            git_root: OnceLock::new(),
            base: args.base.clone(),
            head: args.head.clone(),
            diff_only: args.head.is_none()
                && super::super::changed_files::has_explicit_diff_source(args),
            sources,
            historical: DashMap::new(),
            existence: DashMap::new(),
            #[cfg(test)]
            ref_probe_count: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            git_root_probe_count: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    #[doc(hidden)]
    pub fn base_name(&self) -> Option<&str> {
        self.base.as_deref()
    }

    pub(crate) fn read_base(&self, path: &Path) -> Option<Arc<str>> {
        self.read_base_state(path).into_source()
    }

    #[doc(hidden)]
    pub fn read_base_state(&self, path: &Path) -> RevisionRead {
        self.base
            .as_deref()
            .map_or(RevisionRead::MissingRef, |revision| {
                self.read_revision_state(revision, path)
            })
    }

    pub(in crate::tests) fn read_git_diff_head(&self, path: &Path) -> Option<Arc<str>> {
        self.read_revision_state(self.head.as_deref().unwrap_or("HEAD"), path)
            .into_source()
    }

    pub(crate) fn read_after(&self, path: &Path) -> Option<Arc<str>> {
        self.read_after_state(path).into_source()
    }

    pub(crate) fn read_after_state(&self, path: &Path) -> RevisionRead {
        if self.diff_only {
            return RevisionRead::MissingRef;
        }
        self.read_head_or_checkout(path)
    }

    pub(super) fn read_head_or_checkout(&self, path: &Path) -> RevisionRead {
        self.head.as_deref().map_or_else(
            || match self.sources.read_path(path) {
                Ok(source) => RevisionRead::Present(source),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) =>
                {
                    RevisionRead::Absent
                }
                Err(_) => RevisionRead::Failed,
            },
            |revision| self.read_revision_state(revision, path),
        )
    }

    pub(crate) fn read_after_or_empty(&self, path: &Path) -> Arc<str> {
        self.read_after(path).unwrap_or_else(|| Arc::from(""))
    }

    pub(crate) fn base_ref_exists(&self) -> bool {
        self.base_name()
            .is_some_and(|revision| self.ref_exists(revision))
    }

    pub(crate) fn head_name(&self) -> Option<&str> {
        self.head.as_deref()
    }

    pub(crate) fn head_ref_exists(&self) -> bool {
        self.head_name()
            .is_some_and(|revision| self.ref_exists(revision))
    }

    pub(crate) fn is_diff_only(&self) -> bool {
        self.diff_only
    }

    fn read_revision_state(&self, revision: &str, path: &Path) -> RevisionRead {
        let git_root = self.git_root();
        let relative = crate::codebase::ts_source::relative_slash_path(git_root, path);
        let key = (revision.to_string(), relative.clone());
        let slot = Arc::clone(
            self.historical
                .entry(key)
                .or_insert_with(|| Arc::new(OnceLock::new()))
                .value(),
        );
        match slot.get_or_init(|| git_show_file(git_root, revision, &relative)) {
            HistoricalShowOutcome::Present(source) => RevisionRead::Present(Arc::clone(source)),
            HistoricalShowOutcome::Absent => RevisionRead::Absent,
            HistoricalShowOutcome::MissingRefOrFailed => {
                if self.ref_exists(revision) {
                    RevisionRead::Failed
                } else {
                    RevisionRead::MissingRef
                }
            }
            HistoricalShowOutcome::Failed => RevisionRead::Failed,
        }
    }

    fn ref_exists(&self, revision: &str) -> bool {
        let slot = Arc::clone(
            self.existence
                .entry(revision.to_string())
                .or_insert_with(|| Arc::new(OnceLock::new()))
                .value(),
        );
        *slot.get_or_init(|| {
            #[cfg(test)]
            self.ref_probe_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            git_ref_exists(self.git_root(), revision)
        })
    }

    fn git_root(&self) -> &Path {
        self.git_root.get_or_init(|| {
            #[cfg(test)]
            self.git_root_probe_count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            find_git_root(&self.root).unwrap_or_else(|| self.root.clone())
        })
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "revisions/tests.rs"]
mod tests;
