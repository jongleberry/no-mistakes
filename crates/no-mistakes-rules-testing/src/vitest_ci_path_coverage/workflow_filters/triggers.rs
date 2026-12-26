use super::workflow_paths::WorkflowPathPredicate;
use std::collections::BTreeSet;

/// Which file changes start a workflow, directly or through its callers.
#[derive(Clone, Debug, Default)]
pub(super) struct WorkflowTriggers {
    /// A file event without a path limit starts it.
    pub(super) unrestricted: bool,
    /// Each path limit with the workflow that sets it.
    pub(super) limits: Vec<(String, WorkflowPathPredicate)>,
    /// Uncompilable `paths` or `paths-ignore` globs in this workflow or its callers.
    pub(super) invalid_globs: Vec<InvalidTriggerGlob>,
    /// The workflows whose own events start it.
    pub(super) starts: BTreeSet<String>,
    /// Set when something that is not known may start it too.
    pub(super) unknown: Option<UnknownCaller>,
}

/// A `paths` or `paths-ignore` glob pattern that could not be compiled.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct InvalidTriggerGlob {
    pub workflow: String,
    pub option: String,
    pub error: String,
}

/// Why the callers of a reusable workflow do not say when it runs.
#[derive(Clone, Debug)]
pub enum UnknownCaller {
    /// No workflow of the repository calls this one.
    Uncalled(String),
    /// The callers only call each other.
    Cycle,
}

impl WorkflowTriggers {
    pub(super) fn allows(&self, path: &str) -> bool {
        self.unrestricted
            || self
                .limits
                .iter()
                .any(|(_, predicate)| predicate.allows(path))
    }

    pub(super) fn unknown_caller_only(&self) -> Option<&UnknownCaller> {
        self.limits
            .is_empty()
            .then_some(self.unknown.as_ref())
            .flatten()
    }

    pub(super) fn invalid_glob(&self) -> Option<&InvalidTriggerGlob> {
        self.invalid_globs.first()
    }

    /// The edits that let the workflow start for a path that it leaves out.
    pub(super) fn fixes(&self) -> BTreeSet<String> {
        if self.limits.is_empty() {
            return self
                .starts
                .iter()
                .map(|workflow| format!("add a `pull_request` event to {workflow}"))
                .collect();
        }
        self.limits
            .iter()
            .map(|(workflow, predicate)| {
                let note = match &self.unknown {
                    Some(UnknownCaller::Uncalled(uncalled)) if uncalled == workflow => {
                        " (no local caller was found)".to_string()
                    }
                    Some(UnknownCaller::Uncalled(uncalled)) => {
                        format!(" (no local caller was found for {uncalled})")
                    }
                    _ => String::new(),
                };
                format!("change `{}` in {workflow}{note}", predicate.option)
            })
            .collect()
    }
}
