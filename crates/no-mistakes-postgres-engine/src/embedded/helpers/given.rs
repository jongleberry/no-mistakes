//! Calls that are given the statement a helper returned.

use super::program::Program;
use super::SiteArg;
use std::fmt;
use std::sync::Arc;

/// A call between the helper that returned a statement and the executor that
/// runs it. What the call appends is part of the SQL, so it is run like a call
/// that a helper makes itself.
#[derive(Clone, PartialEq, Eq)]
pub struct GivenCall {
    /// The call as the only statement of a program whose first parameter is the
    /// returned statement.
    pub program: Arc<Program>,
    pub args: Vec<SiteArg>,
    /// Source span of the call. An executor only reads the statement.
    pub span: (u32, u32),
    /// The call may not run, or run more than once, so the SQL is only known
    /// when it appends nothing.
    pub conditional: bool,
}

impl fmt::Debug for GivenCall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GivenCall")
            .field("span", &self.span)
            .field("conditional", &self.conditional)
            .finish_non_exhaustive()
    }
}
