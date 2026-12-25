use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::playwright_hooks::GraphImports;
use crate::codebase::ts_source::SourceStore;
use dashmap::DashMap;
use no_mistakes_playwright::navigation::{collect, FileNavigation};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// Shared across all apps and specs in one graph build.
#[derive(Default)]
pub(super) struct NavigationCache {
    lowered: DashMap<PathBuf, Arc<OnceLock<Option<Arc<FileNavigation>>>>>,
    resolved_fallback: DashMap<(PathBuf, String), Option<PathBuf>>,
    lowered_count: AtomicU64,
}

impl NavigationCache {
    pub(super) fn lowered_count(&self) -> u64 {
        self.lowered_count.load(Ordering::Relaxed)
    }
    pub(super) fn resolve(
        &self,
        imports: GraphImports<'_>,
        specifier: &str,
        importer: &Path,
    ) -> Option<PathBuf> {
        if let Some(target) = imports.resolve_cached(specifier, importer) {
            return target;
        }
        let key = (importer.to_path_buf(), specifier.to_owned());
        if let Some(existing) = self.resolved_fallback.get(&key) {
            return existing.clone();
        }
        let resolved = imports.resolve(specifier, importer);
        self.resolved_fallback.insert(key, resolved.clone());
        resolved
    }

    pub(super) fn facts(
        &self,
        path: &Path,
        facts: &dyn TsFactLookup,
        sources: Option<&SourceStore>,
    ) -> Option<Arc<FileNavigation>> {
        let ts = facts.get_ts_facts(path)?;
        // Nothing in a file that does not parse is proven.
        if ts.parse_error.is_some() || facts.get_playwright_parse_error(path).is_some() {
            return None;
        }
        if let Some(navigation) = ts.playwright_navigation.as_ref() {
            return Some(Arc::clone(navigation));
        }
        let slot = match self.lowered.get(path) {
            Some(existing) => Arc::clone(existing.value()),
            None => Arc::clone(
                self.lowered
                    .entry(path.to_path_buf())
                    .or_insert_with(|| Arc::new(OnceLock::new()))
                    .value(),
            ),
        };
        slot.get_or_init(|| {
            let lowered = lower_from_source(path, ts.source.as_ref(), sources);
            if lowered.is_some() {
                self.lowered_count.fetch_add(1, Ordering::Relaxed);
            }
            lowered
        })
        .clone()
    }
}

fn lower_from_source(
    path: &Path,
    stored: Option<&Arc<str>>,
    sources: Option<&SourceStore>,
) -> Option<Arc<FileNavigation>> {
    let source = stored
        .cloned()
        .or_else(|| no_mistakes_rule_kernel::source_access::reread_source(sources?, path))?;
    let lowered = if is_indexable(path) {
        no_mistakes_ts_facts::ast::with_recovered_program_status_observed(
            path,
            source,
            || {},
            |program, parsed, _, _| collect(program, parsed),
        )
    } else {
        no_mistakes_ts_facts::ast::with_recovered_typescript_program_observed(
            path,
            source,
            || {},
            |program, parsed, _| collect(program, parsed),
        )
    }
    .ok()?;
    Some(Arc::new(lowered))
}
