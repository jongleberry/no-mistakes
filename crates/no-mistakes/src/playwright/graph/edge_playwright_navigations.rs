use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::playwright_hooks::{GraphImports, PlaywrightNavigations, UnreadNavigation};
use crate::codebase::ts_source::SourceStore;
use crate::playwright::analysis::{
    context::{DiscoveredTestFile, TestAnalysisContext},
    test_occurrence_edges::{reached_route_edges, reached_setting_uses},
    types::Edge,
};
use crate::playwright::routes::Route;
use dashmap::DashMap;
use no_mistakes_invocation::RepoPath;
use no_mistakes_playwright::navigation::{FileNavigation, NavigationModules};

#[path = "edge_playwright_navigation_reachability.rs"]
mod reachability;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Follows each spec through the page objects, fixtures and helpers it uses.
pub(super) struct Navigations<'a> {
    pub(super) facts: &'a dyn TsFactLookup,
    pub(super) imports: GraphImports<'a>,
    pub(super) context: &'a TestAnalysisContext<'a>,
    pub(super) lowering: Option<(&'a AnalysisSession, &'a SourceStore)>,
    pub(super) resolve_cache: DashMap<(PathBuf, String), Option<PathBuf>>,
    pub(super) lowered_files: std::sync::atomic::AtomicU64,
}

impl NavigationModules for Navigations<'_> {
    fn unresolved_mount(&self) -> bool {
        matches!(
            self.context.route_index.next_mount,
            no_mistakes_playwright::analysis::context::AppMount::Unresolved { .. }
        )
    }

    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        let key = (importer.to_path_buf(), specifier.to_owned());
        if let Some(cached) = self.resolve_cache.get(&key) {
            return cached.value().clone();
        }
        let resolved = self.imports.resolve(specifier, importer);
        self.resolve_cache.insert(key, resolved.clone());
        resolved
    }

    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>> {
        let ts_facts = self.facts.get_ts_facts(path)?;
        // Nothing in a file that does not parse is proven.
        if ts_facts.parse_error.is_some() || self.facts.get_playwright_parse_error(path).is_some() {
            return None;
        }
        if let Some(existing) = &ts_facts.playwright_navigation {
            return Some(Arc::clone(existing));
        }
        let (session, sources) = self.lowering?;
        sources.get_or_lower_playwright_navigation(path, || {
            let source = no_mistakes_rule_kernel::source_access::reread_source(sources, path)?;
            let lowered = crate::perf_trace::trace("playwright.navigation_lower", || {
                session
                    .with_recovered_program_status(
                        path,
                        &source,
                        |program, parsed, err, panicked| {
                            if err.is_some() || panicked {
                                return None;
                            }
                            self.lowered_files
                                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            Some(no_mistakes_playwright::navigation::collect(program, parsed))
                        },
                    )
                    .ok()
                    .flatten()
            });
            crate::ast::evict_request_parse_cache_path(path);
            lowered
        })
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
        let spec_paths: Vec<PathBuf> = test_files.iter().map(|file| file.path.clone()).collect();
        let observer = crate::diagnostics::current();
        let evaluated = crate::diagnostics::with_observer(observer.clone(), || {
            reachability::evaluate_active_specs(self, &spec_paths)
        });
        let lowered = self
            .lowered_files
            .load(std::sync::atomic::Ordering::Relaxed);
        if lowered > 0 {
            no_mistakes_ts_facts::hooks::record_work("playwright.navigation_files", lowered);
        }
        let reached: Vec<_> = test_files
            .par_iter()
            .zip(evaluated.into_par_iter())
            .map(|(test_file, mut found)| {
                crate::diagnostics::with_observer(observer.clone(), || {
                    let urls = reachability::resolve_relative(self, test_file, &mut found);
                    let base_urls = test_file.base_urls();
                    let opened: Vec<_> = urls
                        .iter()
                        .flat_map(|url| {
                            let paths = self.context.route_index.navigation_paths(url, &base_urls);
                            if paths.is_empty() {
                                return test_file
                                    .unread_origin_path(url)
                                    .and_then(|path| {
                                        self.context
                                            .route_index
                                            .diagnostic_path(&path)
                                            .map(str::to_owned)
                                    })
                                    .into_iter()
                                    .collect();
                            }
                            paths
                        })
                        .map(|url| (test_file.path.clone(), url))
                        .collect();
                    let uses = reached_setting_uses(test_file, self.context, &found.absolute);
                    let edges = reached_route_edges(test_file, self.context, urls);
                    (edges, opened, uses, found)
                })
            })
            .collect();
        let mut edges = Vec::new();
        let mut navigations = PlaywrightNavigations::default();
        let every_page = std::cell::LazyCell::new(|| {
            let config = super::config::possible(self.context.route_index, None);
            with_layouts(
                routes
                    .iter()
                    .map(|route| route.file.clone())
                    .chain(config)
                    .collect(),
            )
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
            let bases = test_file.base_urls();
            for (url, file, line) in found.partial {
                let visits = self.context.route_index.visits(&url, &bases);
                if !visits.uncertain.is_empty() {
                    let paths = visits
                        .uncertain
                        .iter()
                        .map(|page| RepoPath::resolve_os_path(self.context.root, page))
                        .collect();
                    add(file.clone(), Some(line), &with_layouts(paths));
                }
                for path in visits.paths.into_iter().filter(|path| path.contains("${")) {
                    let pages = unlinked
                        .entry(path)
                        .or_insert_with_key(|url| with_layouts(self.unlinked_pages(url)));
                    if !pages.is_empty() {
                        add(file.clone(), Some(line), pages);
                    }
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
            .chain(super::config::possible(self.context.route_index, Some(url)))
            .collect()
    }
}
