use super::{RequestCache, REQUEST_CACHES};
use crate::codebase::playwright_hooks::{UnresolvedPlaywrightCause, UnresolvedPlaywrightProject};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaywrightConfigProjects {
    pub config: String,
    pub path: PathBuf,
    pub complete: bool,
    pub declared_names: BTreeSet<String>,
}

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

pub(crate) fn take_playwright_config_projects() -> Vec<PlaywrightConfigProjects> {
    REQUEST_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        let cache = caches
            .last_mut()
            .expect("runner discovery owns a request cache");
        std::mem::take(&mut cache.playwright_config_projects)
            .into_values()
            .collect()
    })
}

pub(in crate::integration_tests) fn record_playwright_config_projects(
    path: &Path,
    config: String,
    complete: bool,
    declared_names: BTreeSet<String>,
) {
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache.playwright_config_projects.insert(
                path.to_owned(),
                PlaywrightConfigProjects {
                    config,
                    path: path.to_owned(),
                    complete,
                    declared_names,
                },
            );
        }
    });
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
