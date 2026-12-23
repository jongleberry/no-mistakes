use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::playwright_hooks::{GraphImports, UnreadNavigation};
use crate::playwright::analysis::{
    context::{DiscoveredTestFile, TestAnalysisContext},
    test_occurrence_edges::reached_route_edges,
    types::Edge,
};
use no_mistakes_playwright::navigation::{evaluate, FileNavigation, NavigationModules};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Follows each spec through the page objects, fixtures and helpers it uses.
pub(super) struct Navigations<'a> {
    pub(super) facts: &'a dyn TsFactLookup,
    pub(super) imports: GraphImports<'a>,
    pub(super) context: &'a TestAnalysisContext<'a>,
}

impl NavigationModules for Navigations<'_> {
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        self.imports.resolve(specifier, importer)
    }

    fn facts(&self, path: &Path) -> Option<&FileNavigation> {
        let facts = self.facts.get_ts_facts(path)?;
        // Nothing in a file that does not parse is proven.
        let parsed =
            facts.parse_error.is_none() && self.facts.get_playwright_parse_error(path).is_none();
        facts.playwright_navigation.as_deref().filter(|_| parsed)
    }
}

impl Navigations<'_> {
    /// `pages` gives the pages of the app. Only a navigation whose URL is not
    /// readable needs them.
    pub(super) fn collect(
        &self,
        test_files: &[DiscoveredTestFile],
        pages: impl FnOnce() -> Arc<Vec<PathBuf>>,
    ) -> (Vec<Edge>, Vec<UnreadNavigation>) {
        let reached: Vec<_> = test_files
            .par_iter()
            .map(|test_file| {
                let found = evaluate(&test_file.path, self);
                let edges = reached_route_edges(test_file, self.context, found.urls);
                (edges, found.unreadable)
            })
            .collect();
        let mut edges = Vec::new();
        let mut unread = Vec::new();
        let pages = std::cell::LazyCell::new(pages);
        for (test_file, (reached, unreadable)) in test_files.iter().zip(reached) {
            edges.extend(reached);
            unread.extend(unreadable.into_iter().map(|(file, line)| UnreadNavigation {
                spec: test_file.path.clone(),
                file,
                line,
                pages: Arc::clone(&pages),
            }));
        }
        (edges, unread)
    }
}
