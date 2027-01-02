use super::REQUEST_CACHES;
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::JestGap;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(in crate::integration_tests) fn record_unresolved_jest_config(path: &Path, line: u32) {
    record(path, JestGap::Unresolved, line);
}

/// Runs `read` without keeping the gaps that it records, for a reading that no plan uses.
pub(in crate::integration_tests) fn without_jest_gaps<T>(read: impl FnOnce() -> T) -> T {
    let gaps = || {
        REQUEST_CACHES.with(|caches| caches.borrow().last().map(|cache| cache.jest_gaps.clone()))
    };
    let before = gaps();
    let result = read();
    REQUEST_CACHES.with(|caches| {
        if let (Some(cache), Some(before)) = (caches.borrow_mut().last_mut(), before) {
            cache.jest_gaps = before;
        }
    });
    result
}

/// A gap of the whole config, which has no line of its own.
pub(in crate::integration_tests) fn record_jest_gap(path: &Path, gap: JestGap) {
    record(path, gap, 1);
}

pub(in crate::integration_tests) fn record_jest_gap_at(path: &Path, gap: JestGap, line: u32) {
    record(path, gap, line);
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
