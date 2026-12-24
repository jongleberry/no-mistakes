//! Error handlers of a `try` statement.
use super::StmtIr;

#[derive(Clone, Debug)]
pub(crate) struct Handler {
    pub body: Vec<StmtIr>,
    /// The error types it names. `None` takes every type.
    pub types: Option<Vec<String>>,
    /// Whether a condition can let an error of these types past.
    pub filtered: bool,
    /// Whether a Python cancellation, interrupt or exit reaches it.
    pub takes_cancellation: bool,
}

impl Handler {
    pub(in super::super) fn catches_all(&self) -> bool {
        self.types.is_none() && !self.filtered
    }
}
