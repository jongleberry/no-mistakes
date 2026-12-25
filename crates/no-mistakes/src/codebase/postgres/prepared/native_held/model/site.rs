//! What the analysis reports, and where.
use super::NativeLang;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SiteKind {
    HeldPoolQuery,
    External {
        modules: Vec<String>,
        passes_held_pool: bool,
    },
    /// I/O in a goroutine, while only the function that started it holds a connection.
    Concurrent {
        modules: Vec<String>,
    },
    /// I/O after a call or branch where a connection may have been released or failed already.
    MaybeReleased {
        modules: Vec<String>,
        by_call: bool,
    },
    UnresolvedHelper,
    UncertainPool,
    /// An acquisition from an unknown pool while no connection is held.
    UnprovenAcquisition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    pub lang: NativeLang,
    pub line: usize,
    pub callee: String,
    pub kind: SiteKind,
}
