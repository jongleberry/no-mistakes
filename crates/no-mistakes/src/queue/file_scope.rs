//! Which files `projects.<name>.queues.enqueues` and `.workers` select.
//!
//! The queue report and the dependency graph both ask this type, so that
//! `queues check`, `queues edges`, `check` and `dependents` agree. Test planning
//! does not ask it: a test behind a producer outside the globs still runs the job.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::prefix_project_globs;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::{NoMistakesConfig, QueueConfig};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
pub(crate) use no_mistakes_queue_engine::QueueSide;
use std::path::{Path, PathBuf};

/// The compiled scope of one side, the union over all projects.
#[derive(Debug, Clone, Default)]
enum SideScope {
    /// Nothing is narrowed: no project sets the key, a glob selects no file, or
    /// no glob selects a TypeScript or JavaScript file.
    #[default]
    All,
    /// The key is set and every list is empty.
    Off,
    Globs(GlobSet),
}

impl SideScope {
    fn new(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        key: fn(&QueueConfig) -> Option<&[String]>,
    ) -> Self {
        let mut configured = false;
        let mut globs = Vec::new();
        for project in config.projects.values() {
            if let Some(patterns) = key(&project.queues) {
                configured = true;
                globs.extend(prefix_project_globs(project.root.as_deref(), patterns));
            }
        }
        match (configured, globs.is_empty()) {
            (false, _) => Self::All,
            (true, true) => Self::Off,
            // A typo must never hide findings, edges or tests. The files that a
            // misspelled glob meant are unknown, so one such glob is enough to
            // narrow nothing, also next to correct ones. Globs written for another
            // language's queues select files, but say nothing about this side.
            (true, false) => compile(&globs)
                .filter(|globs| all_select(globs, root, files))
                .map_or(Self::All, Self::Globs),
        }
    }

    fn contains(&self, file: &str) -> bool {
        match self {
            Self::All => true,
            Self::Off => false,
            Self::Globs(globs) => globs.is_match(file),
        }
    }
}

/// Whether every glob selects a file, and one of them a TypeScript or JavaScript file.
fn all_select(globs: &GlobSet, root: &Path, files: &[PathBuf]) -> bool {
    let mut selects = vec![false; globs.len()];
    let mut indexable = false;
    for file in files {
        for index in globs.matches(relative_slash_path(root, file)) {
            selects[index] = true;
            indexable |= is_indexable(file);
        }
    }
    indexable && selects.into_iter().all(|selected| selected)
}

fn compile(globs: &[String]) -> Option<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for glob in globs {
        builder.add(
            GlobBuilder::new(glob)
                .literal_separator(false)
                .build()
                .ok()?,
        );
    }
    builder.build().ok()
}

/// Both sides, compiled once per request.
#[derive(Debug, Clone, Default)]
pub(crate) struct QueueFileScope {
    enqueues: SideScope,
    workers: SideScope,
}

impl QueueFileScope {
    /// `files` are all visible files of the request, before any `--filter`.
    pub(crate) fn new(root: &Path, config: &NoMistakesConfig, files: &[PathBuf]) -> Self {
        Self {
            enqueues: SideScope::new(root, config, files, |queues| queues.enqueues.as_deref()),
            workers: SideScope::new(root, config, files, |queues| queues.workers.as_deref()),
        }
    }

    /// Reads every visible file, like `empty-glob` does. The file list of a
    /// caller can be narrower and would make a correct glob look empty.
    pub(crate) fn from_session(
        root: &Path,
        config: &NoMistakesConfig,
        session: &AnalysisSession,
    ) -> Self {
        if config.queue_topology_configured() {
            Self::new(root, config, &session.dataset(root).paths_for(root))
        } else {
            Self::new(root, config, &[])
        }
    }

    fn side(&self, side: QueueSide) -> &SideScope {
        match side {
            QueueSide::Enqueues => &self.enqueues,
            QueueSide::Workers => &self.workers,
        }
    }

    /// Whether the root-relative `file` takes part on `side`.
    pub(crate) fn contains(&self, side: QueueSide, file: &str) -> bool {
        self.side(side).contains(file)
    }

    pub(crate) fn contains_path(&self, side: QueueSide, root: &Path, path: &Path) -> bool {
        self.contains(side, &relative_slash_path(root, path))
    }

    pub(crate) fn is_off(&self, side: QueueSide) -> bool {
        matches!(self.side(side), SideScope::Off)
    }
}
