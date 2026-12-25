use super::playwright_navigation_cache::NavigationCache;
use crate::codebase::check_facts::PlaywrightOccurrenceKey;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::playwright_hooks::{GraphImports, PlaywrightNavigations, UnreadNavigation};
use crate::codebase::ts_source::SourceStore;
use crate::playwright::analysis::{
    context::{DiscoveredTestFile, TestAnalysisContext},
    test_file,
    test_occurrence_edges::{reached_route_edges, reached_setting_uses},
    types::Edge,
};
use crate::playwright::config::Settings;
use crate::playwright::routes::Route;
use no_mistakes_invocation::RepoPath;
use no_mistakes_playwright::navigation::{
    evaluate_with_bases, prepare_shared_bases, FileNavigation, NavigationModules,
};
use no_mistakes_playwright::url::normalize_url;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Collect route edges found directly inside discovered test files.
pub(super) fn direct_test_edges(
    test_files: &[DiscoveredTestFile],
    facts: Option<&dyn TsFactLookup>,
    settings: &Settings,
    test_analysis: &TestAnalysisContext<'_>,
) -> Vec<Edge> {
    test_files
        .par_iter()
        .filter_map(
            |test_file| match facts.and_then(|f| f.get_playwright_facts(&test_file.path)) {
                Some(playwright) => {
                    let attributes = test_file.test_id_attributes();
                    let key = PlaywrightOccurrenceKey::new(
                        &settings.navigation_helpers,
                        &settings.selector_wrappers,
                        &settings.selector_attributes,
                        &settings.component_selector_attributes,
                        settings.html_ids,
                        &attributes,
                    );
                    playwright.select(&key).map(|occurrences| {
                        test_file::analyze_test_occurrences(test_file, test_analysis, &occurrences)
                            .edges
                    })
                }
                None => {
                    if facts
                        .is_some_and(|f| f.get_playwright_parse_error(&test_file.path).is_some())
                    {
                        return None;
                    }
                    test_file::analyze_test_file(test_file, test_analysis)
                        .ok()
                        .map(|analysis| analysis.edges)
                }
            },
        )
        .flatten()
        .collect()
}

/// Follows each spec through the page objects, fixtures and helpers it uses.
pub(super) struct Navigations<'a> {
    pub(super) facts: &'a dyn TsFactLookup,
    pub(super) imports: GraphImports<'a>,
    pub(super) sources: Option<&'a SourceStore>,
    pub(super) cache: &'a NavigationCache,
    pub(super) context: &'a TestAnalysisContext<'a>,
}

impl NavigationModules for Navigations<'_> {
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        self.cache.resolve(self.imports, specifier, importer)
    }

    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>> {
        self.cache.facts(path, self.facts, self.sources)
    }

    fn is_unparsed(&self, path: &Path) -> bool {
        let facts = self.facts.get_ts_facts(path);
        facts.is_some_and(|facts| facts.parse_error.is_some())
            || self.facts.get_playwright_parse_error(path).is_some()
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
    ) -> (Vec<Edge>, PlaywrightNavigations) {
        if test_files.is_empty() {
            return (Vec::new(), PlaywrightNavigations::default());
        }
        let reached = crate::perf_trace::trace("playwright.navigation_evaluate", || {
            let spec_paths: Vec<&Path> =
                test_files.iter().map(|file| file.path.as_path()).collect();
            let bases = prepare_shared_bases(&spec_paths, self);
            test_files
                .par_iter()
                .map(|test_file| {
                    let mut found = evaluate_with_bases(&test_file.path, self, &bases);
                    let urls = std::mem::take(&mut found.urls);
                    let base_urls = test_file.base_urls();
                    let opened: Vec<_> = urls
                        .iter()
                        .filter_map(|url| {
                            normalize_url(url, &base_urls)
                                .or_else(|| test_file.unread_origin_path(url))
                        })
                        .map(|url| (test_file.path.clone(), url))
                        .collect();
                    let uses = reached_setting_uses(test_file, self.context, &found.absolute);
                    let edges = reached_route_edges(test_file, self.context, urls);
                    (edges, opened, uses, found)
                })
                .collect::<Vec<_>>()
        });
        let mut edges = Vec::new();
        let mut navigations = PlaywrightNavigations::default();
        let every_page = std::cell::LazyCell::new(|| {
            with_layouts(routes.iter().map(|route| route.file.clone()).collect())
        });
        // Many specs open the same pattern.
        let mut unlinked = HashMap::new();
        for (test_file, (reached, opened, uses, found)) in test_files.iter().zip(reached) {
            edges.extend(reached);
            navigations.opened.extend(opened);
            navigations.browser_setting_uses.extend(uses);
            let mut add = |file, line, pages: &Arc<Vec<PathBuf>>| {
                navigations.unread.push(UnreadNavigation {
                    spec: test_file.path.clone(),
                    file,
                    line,
                    pages: Arc::clone(pages),
                });
            };
            for (file, line) in found.unreadable {
                add(file, Some(line), &every_page);
            }
            for file in found.unparsed {
                add(file, None, &every_page);
            }
            for (url, file, line) in found.partial {
                let Some(url) = normalize_url(&url, &test_file.base_urls()) else {
                    continue;
                };
                let pages = unlinked
                    .entry(url)
                    .or_insert_with_key(|url| with_layouts(self.unlinked_pages(url)));
                if !pages.is_empty() {
                    add(file, Some(line), pages);
                }
            }
        }
        (edges, navigations)
    }

    fn unlinked_pages(&self, url: &str) -> Vec<PathBuf> {
        let routes = self.context.route_index.unlinked(url);
        let files = routes.iter().map(|route| route.route_file.as_str());
        files
            .map(|file| RepoPath::resolve_os_path(self.context.root, file))
            .collect()
    }
}
