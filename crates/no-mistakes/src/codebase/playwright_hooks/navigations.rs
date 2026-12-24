use crate::codebase::dependencies::graph::Edge;
use std::path::PathBuf;
use std::sync::Arc;

/// What the Playwright specs of a graph open.
#[derive(Default)]
pub(crate) struct PlaywrightRouteEdges {
    pub(crate) edges: Vec<Edge>,
    pub(crate) navigations: PlaywrightNavigations,
}

#[derive(Default)]
pub(crate) struct PlaywrightNavigations {
    pub(crate) unread: Vec<UnreadNavigation>,
    /// Each spec with a URL it opens, also one that no page answers any more.
    pub(crate) opened: Vec<(PathBuf, String)>,
}

impl PlaywrightNavigations {
    pub(crate) fn extend(&mut self, other: Self) {
        self.unread.extend(other.unread);
        self.opened.extend(other.opened);
    }

    pub(crate) fn sort(&mut self) {
        self.unread.sort();
        self.unread.dedup();
        self.opened.sort();
        self.opened.dedup();
    }
}

/// A navigation a spec reaches but whose URL is not readable, or only in part.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct UnreadNavigation {
    pub(crate) spec: PathBuf,
    pub(crate) file: PathBuf,
    /// The `goto` call, or `None` when the whole file does not parse.
    pub(crate) line: Option<u32>,
    /// The pages and layouts the navigation can open without a link to them.
    pub(crate) pages: Arc<Vec<PathBuf>>,
}
