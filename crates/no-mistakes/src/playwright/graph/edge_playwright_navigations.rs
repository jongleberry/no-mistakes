use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::playwright_hooks::{GraphImports, UnreadNavigation};
use crate::playwright::analysis::{
    context::{DiscoveredTestFile, TestAnalysisContext},
    test_occurrence_edges::reached_route_edges,
    types::Edge,
};
use crate::playwright::routes::Route;
use no_mistakes_invocation::RepoPath;
use no_mistakes_playwright::navigation::{evaluate, FileNavigation, NavigationModules};
use no_mistakes_playwright::url::normalize_url;
use rayon::prelude::*;
use std::collections::HashMap;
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
    /// `with_layouts` adds the layouts around some pages. Only a navigation whose
    /// URL is not readable needs them.
    pub(super) fn collect(
        &self,
        test_files: &[DiscoveredTestFile],
        routes: &[Route],
        with_layouts: impl Fn(Vec<PathBuf>) -> Arc<Vec<PathBuf>>,
    ) -> (Vec<Edge>, Vec<UnreadNavigation>) {
        let reached: Vec<_> = test_files
            .par_iter()
            .map(|test_file| {
                let mut found = evaluate(&test_file.path, self);
                let urls = std::mem::take(&mut found.urls);
                let edges = reached_route_edges(test_file, self.context, urls);
                (edges, found)
            })
            .collect();
        let mut edges = Vec::new();
        let mut unread = Vec::new();
        let every_page = std::cell::LazyCell::new(|| {
            with_layouts(routes.iter().map(|route| route.file.clone()).collect())
        });
        // Many specs open the same pattern.
        let mut unlinked = HashMap::new();
        for (test_file, (reached, found)) in test_files.iter().zip(reached) {
            edges.extend(reached);
            let mut add = |file, line, pages: &Arc<Vec<PathBuf>>| {
                unread.push(UnreadNavigation {
                    spec: test_file.path.clone(),
                    file,
                    line,
                    pages: Arc::clone(pages),
                });
            };
            for (file, line) in found.unreadable {
                add(file, line, &every_page);
            }
            for (url, file, line) in found.partial {
                let Some(url) = normalize_url(&url, &test_file.base_urls()) else {
                    continue;
                };
                let pages = unlinked
                    .entry(url)
                    .or_insert_with_key(|url| with_layouts(self.unlinked_pages(url)));
                if !pages.is_empty() {
                    add(file, line, pages);
                }
            }
        }
        (edges, unread)
    }

    fn unlinked_pages(&self, url: &str) -> Vec<PathBuf> {
        let routes = self.context.route_index.unlinked(url);
        let files = routes.iter().map(|route| route.route_file.as_str());
        files
            .map(|file| RepoPath::resolve_os_path(self.context.root, file))
            .collect()
    }
}
