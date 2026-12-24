//! Which files `projects.<name>.queues.enqueues` and `.workers` select.
//!
//! The queue report and the dependency graph both ask this type, so that
//! `queues check`, `queues edges`, `check` and `tests plan` agree.

use crate::codebase::dependencies::graph::prefix_project_globs;
use crate::config::v2::schema::{NoMistakesConfig, QueueConfig};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
pub(crate) use no_mistakes_rules_queues::QueueSide;
use std::path::Path;

/// The compiled scope of one side, the union over all projects.
#[derive(Debug, Clone, Default)]
enum SideScope {
    /// No project sets the key, so nothing is narrowed.
    #[default]
    All,
    /// The key is set and every list is empty.
    Off,
    Globs(GlobSet),
}

impl SideScope {
    fn new(config: &NoMistakesConfig, key: fn(&QueueConfig) -> Option<&[String]>) -> Self {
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
            // A glob that does not compile leaves the side unnarrowed, so that
            // a typo never hides findings.
            (true, false) => compile(&globs).map_or(Self::All, Self::Globs),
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
    pub(crate) fn new(config: &NoMistakesConfig) -> Self {
        Self {
            enqueues: SideScope::new(config, |queues| queues.enqueues.as_deref()),
            workers: SideScope::new(config, |queues| queues.workers.as_deref()),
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
        self.contains(
            side,
            &crate::codebase::ts_source::relative_slash_path(root, path),
        )
    }

    pub(crate) fn is_off(&self, side: QueueSide) -> bool {
        matches!(self.side(side), SideScope::Off)
    }
}
