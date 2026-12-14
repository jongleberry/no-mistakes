use super::{RequestCache, REQUEST_CACHES};
use crate::codebase::playwright_hooks::{UnresolvedPlaywrightCause, UnresolvedPlaywrightProject};
use std::path::Path;

pub(crate) fn take_unresolved_projects() -> Vec<UnresolvedPlaywrightProject> {
    REQUEST_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        let cache = caches
            .last_mut()
            .expect("runner discovery owns a request cache");
        std::mem::take(&mut cache.unresolved_projects)
            .into_values()
            .collect()
    })
}

pub(in crate::integration_tests) fn record_unresolved_projects(
    path: &Path,
    line: u32,
    cause: UnresolvedPlaywrightCause,
) {
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            let entry = UnresolvedPlaywrightProject {
                path: path.to_owned(),
                line,
                cause,
            };
            RequestCache::record_unresolved(cache, entry);
        }
    });
}
