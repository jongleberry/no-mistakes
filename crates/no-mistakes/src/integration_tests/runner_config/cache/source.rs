use super::REQUEST_CACHES;
use anyhow::Result;
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

thread_local! {
    static SOURCE_SCOPES: RefCell<Vec<Arc<crate::codebase::ts_source::SourceStore>>> = const { RefCell::new(Vec::new()) };
}
struct SourceScope;
impl Drop for SourceScope {
    fn drop(&mut self) {
        SOURCE_SCOPES.with(|sources| {
            sources.borrow_mut().pop();
        });
    }
}

pub fn with_request_sources<T>(
    sources: Arc<crate::codebase::ts_source::SourceStore>,
    collect: impl FnOnce() -> T,
) -> T {
    SOURCE_SCOPES.with(|scopes| scopes.borrow_mut().push(sources));
    let _scope = SourceScope;
    collect()
}

pub(in crate::integration_tests) fn cached_sources(
) -> Option<Arc<crate::codebase::ts_source::SourceStore>> {
    SOURCE_SCOPES
        .with(|sources| sources.borrow().last().cloned())
        .or_else(|| {
            REQUEST_CACHES.with(|caches| {
                caches
                    .borrow()
                    .last()
                    .and_then(|request| request.sources.clone())
            })
        })
}

fn read_from_source_store(
    sources: &crate::codebase::ts_source::SourceStore,
    path: &Path,
) -> Result<Arc<str>> {
    read_config_path(sources, path)
        .map_err(|error| anyhow::anyhow!("reading {}: {}", path.display(), error))
}

fn read_config_path(
    sources: &crate::codebase::ts_source::SourceStore,
    path: &Path,
) -> no_mistakes_ts_analysis::source_access::SourceReadOutcome {
    if crate::codebase::dependencies::extract::is_indexable(path) {
        sources.read_source_path(path)
    } else {
        sources.read_path(path)
    }
}

pub(in crate::integration_tests) fn read_runner_config(
    framework: crate::integration_tests::types::Framework,
    path: &Path,
    prepared: Option<&crate::codebase::ts_source::SourceStore>,
) -> Result<Arc<str>> {
    let read = if let Some(store) = prepared {
        store.read_path(path)
    } else if let Some(store) = cached_sources() {
        read_config_path(&store, path)
    } else {
        std::fs::read_to_string(path)
            .map(Arc::from)
            .map_err(Arc::new)
    };
    read.map_err(|error| config_read_error(framework, path, &error))
}

fn config_read_error(
    framework: crate::integration_tests::types::Framework,
    path: &Path,
    error: &std::io::Error,
) -> anyhow::Error {
    let reason = match error.kind() {
        std::io::ErrorKind::NotFound => "does not exist",
        std::io::ErrorKind::PermissionDenied => "cannot be read. Please grant read access to the config and search access to its parent directories",
        _ => "could not be read",
    };
    anyhow::anyhow!(
        "{} config {reason}: {}: {error}",
        framework.as_str(),
        path.display()
    )
}

pub(in crate::integration_tests) fn read_request_source(path: &Path) -> Result<Arc<str>> {
    match cached_sources() {
        Some(sources) => read_from_source_store(&sources, path),
        None => std::fs::read_to_string(path)
            .map(Arc::<str>::from)
            .map_err(anyhow::Error::from),
    }
}

pub(in crate::integration_tests) fn scoped_resolver<'a>(
    catalog: &'a crate::codebase::ts_resolver::TsConfigCatalog,
    visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) -> crate::codebase::ts_resolver::ScopedImportResolver<'a> {
    let resolver =
        crate::codebase::ts_resolver::ScopedImportResolver::from_visible(catalog, visible);
    match cached_sources() {
        Some(sources) => resolver
            .with_sources(sources as Arc<dyn no_mistakes_ts_analysis::source_access::SourceAccess>),
        None => resolver,
    }
}

pub(in crate::integration_tests::runner_config) fn read_request_source_with_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    path: &Path,
) -> Result<Arc<str>> {
    match cached_sources() {
        Some(sources) => read_from_source_store(&sources, path),
        None => session
            .read_source(path)
            .map_err(|error| anyhow::anyhow!("reading {}: {}", path.display(), error)),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
