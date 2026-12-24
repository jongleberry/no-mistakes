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
    /// I/O after a call that may have given the connection back.
    MaybeReleased {
        modules: Vec<String>,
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
