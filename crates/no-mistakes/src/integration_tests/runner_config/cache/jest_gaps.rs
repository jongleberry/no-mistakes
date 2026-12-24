use super::REQUEST_CACHES;
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::JestGap;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(in crate::integration_tests) fn record_unresolved_jest_config(path: &Path, line: u32) {
    record(path, JestGap::Unresolved, line);
}

/// A gap of the whole config, which has no line of its own.
pub(in crate::integration_tests) fn record_jest_gap(path: &Path, gap: JestGap) {
    record(path, gap, 1);
}

/// A config that is planned itself loses nothing where another config lists it.
pub(in crate::integration_tests) fn forget_ignored_jest_projects(path: &Path) {
    let key = (normalize_path(path), JestGap::IgnoredProjects);
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache.jest_gaps.remove(&key);
        }
    });
}

pub(crate) fn take_jest_gaps() -> BTreeMap<(PathBuf, JestGap), u32> {
    REQUEST_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        let cache = caches.last_mut().expect("missing runner cache");
        std::mem::take(&mut cache.jest_gaps)
    })
}

fn record(path: &Path, gap: JestGap, line: u32) {
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache.jest_gaps.insert((path.to_owned(), gap), line);
        }
    });
}
