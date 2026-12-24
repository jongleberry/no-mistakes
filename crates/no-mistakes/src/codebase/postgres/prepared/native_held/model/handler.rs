//! Error handlers of a `try` statement.
use super::StmtIr;
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub(crate) struct Handler {
    pub body: Vec<StmtIr>,
    /// The error types it names. `None` takes every type.
    pub types: Option<Vec<String>>,
    /// Names that each take every error of `types`, such as the enum of a Swift case.
    pub wider: Vec<String>,
    /// Whether a condition can let an error of these types past.
    pub filtered: bool,
    /// Whether a Python cancellation, interrupt or exit reaches it.
    pub takes_cancellation: bool,
}

impl Handler {
    pub(in super::super) fn catches_all(&self) -> bool {
        self.types.is_none() && !self.filtered
    }

    /// Whether handlers for the types in `taken` leave no error for this one.
    pub(in super::super) fn is_covered_by(&self, taken: &BTreeSet<String>) -> bool {
        let known = |name: &String| taken.contains(name);
        let types = self.types.as_ref();
        types.is_some_and(|types| types.iter().all(known) || self.wider.iter().any(known))
    }
}
