use super::Token;
use super::{current_request_parse_cache, with_request_parse_cache};
use oxc_ast::ast::Program;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

thread_local! {
    static TOKEN_DEMAND: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static TOKEN_PATHS: RefCell<Option<Arc<BTreeSet<PathBuf>>>> = const { RefCell::new(None) };
}

struct DemandGuard(Option<PathBuf>);

impl Drop for DemandGuard {
    fn drop(&mut self) {
        TOKEN_DEMAND.replace(self.0.take());
    }
}

pub(super) fn requested(path: &Path) -> bool {
    TOKEN_DEMAND.with(|demand| demand.borrow().as_deref() == Some(path))
        || TOKEN_PATHS.with(|paths| {
            paths
                .borrow()
                .as_ref()
                .is_some_and(|paths| paths.contains(path))
        })
}

struct ScopedPaths(Option<Arc<BTreeSet<PathBuf>>>);

impl Drop for ScopedPaths {
    fn drop(&mut self) {
        TOKEN_PATHS.replace(self.0.take());
    }
}

/// Declare token demand for programs that runner preparation may visit.
#[doc(hidden)]
pub fn with_token_paths<T>(paths: Arc<BTreeSet<PathBuf>>, run: impl FnOnce() -> T) -> T {
    let _guard = ScopedPaths(TOKEN_PATHS.replace(Some(paths)));
    run()
}

pub fn with_token_demand<T>(path: &Path, enabled: bool, run: impl FnOnce() -> T) -> T {
    if !enabled {
        return run();
    }
    let _guard = DemandGuard(TOKEN_DEMAND.replace(Some(crate::path_norm::normalize_path(path))));
    with_request_parse_cache(run)
}

pub fn with_cached_tokens<T>(
    path: &Path,
    program: &Program<'_>,
    project: impl FnOnce(&[Token]) -> T,
) -> Option<T> {
    current_request_parse_cache()?.project_tokens(path, program, project)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
