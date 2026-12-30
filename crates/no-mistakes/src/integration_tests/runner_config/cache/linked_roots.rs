use super::REQUEST_CACHES;
use std::path::PathBuf;

/// A runner discovery root (`testDir` for Playwright, `roots` entry for Jest)
/// that resolved through one or more directory symlinks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkedDiscoveryRoot {
    pub(crate) runner: &'static str,
    pub(crate) config: String,
    pub(crate) written_dir: PathBuf,
    pub(crate) projected_dir: PathBuf,
    pub(crate) followed: Vec<PathBuf>,
}

pub(in crate::integration_tests) fn record_linked_root(entry: LinkedDiscoveryRoot) {
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache.linked_roots.push(entry);
        }
    });
}

pub(crate) fn take_linked_roots() -> Vec<LinkedDiscoveryRoot> {
    REQUEST_CACHES.with(|caches| {
        caches
            .borrow_mut()
            .last_mut()
            .map(|cache| std::mem::take(&mut cache.linked_roots))
            .unwrap_or_default()
    })
}

pub(in crate::integration_tests) fn project_linked_dir(
    runner: &'static str,
    config: &str,
    written_dir: PathBuf,
) -> PathBuf {
    let Some(links) = super::cached_sources()
        .and_then(|s| s.plan_links.get().cloned())
        .filter(|l| !l.directory_links.is_empty())
    else {
        return written_dir;
    };
    let mut followed = Vec::new();
    let Some(projected_dir) = links
        .project_walk(&written_dir, false, |link| followed.push(link.to_owned()))
        .pop()
    else {
        return written_dir;
    };
    record_linked_root(LinkedDiscoveryRoot {
        runner,
        config: config.to_string(),
        written_dir,
        projected_dir: projected_dir.clone(),
        followed,
    });
    projected_dir
}
