use super::REQUEST_CACHES;
use std::path::PathBuf;

/// A runner discovery root (`testDir` for Playwright, `roots` entry for Jest)
/// that resolved through one or more directory symlinks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkedDiscoveryRoot {
    pub(crate) runner: &'static str,
    pub(crate) config: String,
    pub(crate) project: Option<String>,
    pub(crate) written_dir: PathBuf,
    pub(crate) projected_dir: PathBuf,
    pub(crate) followed: Vec<PathBuf>,
}

fn record_linked_root(entry: LinkedDiscoveryRoot) {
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

/// Compile runner filters against the paths the runner sees. Only the
/// discovery lookup maps these names back to inventory keys.
pub(in crate::integration_tests) fn linked_visible_files(
    runner: &'static str,
    config: &str,
    project: Option<&str>,
    roots: &[PathBuf],
    visible: Option<&crate::fx::PathSet>,
) -> Option<crate::fx::PathSet> {
    let links = super::cached_sources()
        .and_then(|s| s.plan_links.get().cloned())
        .filter(|l| l.has_directory_links())?;
    let mut files = None;
    for written_dir in roots {
        let mut followed = Vec::new();
        let Some(projected_dir) = links
            .project_walk(written_dir, false, |link| followed.push(link.to_owned()))
            .pop()
        else {
            continue;
        };
        if let Some(visible) = visible {
            let paths = files.get_or_insert_with(|| visible.clone());
            paths.extend(visible.iter().filter_map(|path| {
                path.strip_prefix(&projected_dir)
                    .ok()
                    .map(|rest| written_dir.join(rest))
            }));
        }
        record_linked_root(LinkedDiscoveryRoot {
            runner,
            config: config.to_owned(),
            project: project.map(str::to_owned),
            written_dir: written_dir.clone(),
            projected_dir,
            followed,
        });
    }
    files
}
