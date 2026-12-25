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
    /// Line of the call in the caller's file.
    pub line: u32,
    /// Whether the call's return value is used by the caller.
    pub value_used: bool,
    /// A loop or a callback runs the call any number of times, so the SQL is
    /// only known when it appends nothing.
    pub repeated: bool,
}

/// What happened to a returned statement before its executor ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GivenStep {
    Call(GivenCall),
    /// An unmodeled reference exposed the statement, like a literal `sql`.
    Escaped {
        at: u32,
        line: u32,
        repeated: bool,
    },
    /// The two arms of a branch. One that leaves the statement alone is empty.
    Either(Vec<GivenStep>, Vec<GivenStep>),
}

impl GivenStep {
    /// Whether a loop or a callback repeats a call in here.
    pub(crate) fn repeats(&self) -> bool {
        match self {
            Self::Call(call) => call.repeated,
            Self::Escaped { repeated, .. } => *repeated,
            Self::Either(left, right) => left.iter().chain(right).any(Self::repeats),
        }
    }

    /// The first call or escape location in source order.
    pub(crate) fn first_location(&self) -> Option<(u32, u32)> {
        match self {
            Self::Call(call) => Some((call.span.0, call.line)),
            Self::Escaped { at, line, .. } => Some((*at, *line)),
            Self::Either(left, right) => left.iter().chain(right).find_map(Self::first_location),
        }
    }

    /// The earliest end offset (or escape offset) of any call or escape in this step.
    pub(crate) fn first_end(&self) -> Option<u32> {
        match self {
            Self::Call(call) => Some(call.span.1),
            Self::Escaped { at, .. } => Some(*at),
            Self::Either(left, right) => left.iter().chain(right).filter_map(Self::first_end).min(),
        }
    }
}

impl fmt::Debug for GivenCall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GivenCall")
            .field("span", &self.span)
            .field("value_used", &self.value_used)
            .field("repeated", &self.repeated)
            .finish_non_exhaustive()
    }
}
