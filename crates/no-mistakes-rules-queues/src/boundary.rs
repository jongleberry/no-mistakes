use std::path::{Path, PathBuf};

pub trait PathRemapper {
    fn remap(&self, path: &Path) -> Option<PathBuf>;
}

/// One side of a queue relationship, scoped by `projects.<name>.queues`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueSide {
    /// Producers, scoped by `enqueues`.
    Enqueues,
    /// Workers, scoped by `workers`.
    Workers,
}

pub trait TestScopeMatcher {
    fn allow_audit(&self) -> Option<&QueueAudit> {
        None
    }

    /// Whether the root-relative `file` takes part on `side`.
    fn in_queue_scope(&self, _side: QueueSide, _file: &str) -> bool {
        true
    }

    /// Whether the configuration switched `side` off with `[]`.
    fn queue_side_off(&self, _side: QueueSide) -> bool {
        false
    }

    fn is_match(&self, root: &Path, path: &Path) -> bool;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct EmptyTestScope;

impl TestScopeMatcher for EmptyTestScope {
    fn is_match(&self, _root: &Path, _path: &Path) -> bool {
        false
    }
}

use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct QueueAudit {
    pub state: AllowUsage,
    pub retention: AllowUsage,
    pub incomplete: AtomicBool,
}

/// Match once per file. A path match alone is not proof of suppression.
pub(crate) struct Allowance<'a> {
    matches: Vec<usize>,
    usage: Option<&'a AllowUsage>,
    audit: Option<&'a QueueAudit>,
}

impl<'a> Allowance<'a> {
    pub(crate) fn new(
        root: &Path,
        path: &Path,
        set: Option<&globset::GlobSet>,
        scope: &'a dyn TestScopeMatcher,
        select: impl FnOnce(&QueueAudit) -> &AllowUsage,
    ) -> Self {
        let matches = set
            .map(|set| set.matches(crate::relative_string(root, path)))
            .unwrap_or_default();
        let audit = scope.allow_audit();
        Self {
            matches,
            usage: audit.map(select),
            audit,
        }
    }

    pub(crate) fn allowed(&self) -> bool {
        !self.matches.is_empty()
    }

    pub(crate) fn suppresses(&self) -> bool {
        if self.allowed() {
            if let Some(usage) = self.usage {
                usage.suppress((0..).map(|index| self.matches.binary_search(&index).is_ok()));
            }
        }
        self.allowed()
    }

    pub(crate) fn abstains(&self) -> bool {
        if let Some(audit) = self.audit {
            audit.incomplete.store(true, Ordering::Relaxed);
        }
        self.allowed()
    }
}
