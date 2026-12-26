use std::path::{Path, PathBuf};

use super::{project_filter::fallback_test_path, runner::TestRunner, test_filter::TestFileFilter};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SnapshotKind {
    ExternalSnap,
    NodeSibling,
    PlaywrightDir,
}

const SOURCE_EXTENSIONS: &[&str] = &[
    "ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs", "cs", "rs", "py", "go", "rb", "php",
    "java", "kt", "swift", "ex", "exs", "dart",
];

/// Returns `true` when `rel_path` is a snapshot data file rather than a
/// runnable test. This covers standalone snapshot extensions as well as files
/// nested under conventional snapshot directories.
pub fn is_snapshot_path(rel_path: &str) -> bool {
    let mut parts = rel_path.split('/');
    let name = parts.next_back().unwrap_or("");
    is_snapshot_filename(name) || parts.any(is_snapshot_directory)
}

fn is_snapshot_filename(name: &str) -> bool {
    name.ends_with(".snap")
        || name.ends_with(".snap.new")
        || is_node_snapshot_filename(name)
        || name.ends_with(".ambr")
        || is_verify_snapshot_filename(name)
}

fn is_node_snapshot_filename(name: &str) -> bool {
    name.strip_suffix(".snapshot")
        .is_some_and(|stem| has_ts_js_extension(Path::new(stem)))
}

fn is_verify_snapshot_filename(name: &str) -> bool {
    [".verified.", ".received."].into_iter().any(|marker| {
        name.rsplit_once(marker).is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && !ext.is_empty()
                && !ext.contains('.')
                && !SOURCE_EXTENSIONS.contains(&ext)
        })
    })
}

fn is_snapshot_directory(dir: &str) -> bool {
    dir == "__snapshots__" || dir == "__Snapshots__" || playwright_snapshot_dir_owner(dir).is_some()
}

pub(crate) fn playwright_snapshot_dir_owner(dir: &str) -> Option<&str> {
    let owner = dir.strip_suffix("-snapshots")?;
    has_ts_js_extension(Path::new(owner)).then_some(owner)
}

fn has_ts_js_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| crate::codebase::ts_source::TS_JS_EXTENSIONS.contains(&ext))
}

/// Resolves the candidate owning test file for a snapshot path when the
/// runner's built-in convention identifies a single test file.
pub(crate) fn snapshot_owner_candidate(
    root: &Path,
    snapshot: &Path,
) -> Option<(PathBuf, SnapshotKind)> {
    let mut current = snapshot.parent();
    while let Some(dir) = current {
        if !dir.starts_with(root) || dir == root {
            break;
        }
        if let Some(owner_name) = dir
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(playwright_snapshot_dir_owner)
        {
            return dir
                .parent()
                .map(|parent| (parent.join(owner_name), SnapshotKind::PlaywrightDir));
        }
        current = dir.parent();
    }

    let directory = snapshot.parent()?;
    if snapshot.extension().is_some_and(|ext| ext == "snap")
        && directory
            .file_name()
            .is_some_and(|name| name == "__snapshots__")
    {
        let owner = directory.parent()?.join(snapshot.file_stem()?);
        return has_ts_js_extension(&owner).then_some((owner, SnapshotKind::ExternalSnap));
    }

    if snapshot.extension().is_some_and(|ext| ext == "snapshot") {
        let owner = directory.join(snapshot.file_stem()?);
        return has_ts_js_extension(&owner).then_some((owner, SnapshotKind::NodeSibling));
    }

    None
}

impl TestFileFilter {
    pub(crate) fn is_snapshot_owner_for(
        &self,
        root: &Path,
        path: &Path,
        kind: SnapshotKind,
    ) -> bool {
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        if self.always_includes(&rel) {
            return true;
        }
        match kind {
            SnapshotKind::ExternalSnap => {
                let vitest_configured = self
                    .suites
                    .iter()
                    .any(|suite| suite.runner == TestRunner::Vitest);
                let mut included_by_external = false;
                for suite in self.suites.iter().filter(|suite| {
                    matches!(
                        suite.runner,
                        TestRunner::Jest | TestRunner::Vitest | TestRunner::Bun
                    )
                }) {
                    if suite.filter.is_match(&rel) {
                        return true;
                    }
                    included_by_external |= suite.filter.includes(&rel);
                }
                !vitest_configured
                    && !included_by_external
                    && fallback_test_path(&rel)
                    && self.is_match_rel(&rel)
            }
            SnapshotKind::NodeSibling => self.runner_snapshot_owner(&rel, TestRunner::Node),
            SnapshotKind::PlaywrightDir => self.runner_snapshot_owner(&rel, TestRunner::Playwright),
        }
    }

    fn runner_snapshot_owner(&self, rel: &str, runner: TestRunner) -> bool {
        if self.suites.iter().any(|suite| suite.runner == runner) {
            return self
                .suites
                .iter()
                .any(|suite| suite.runner == runner && suite.filter.is_match(rel));
        }
        !self.suites.iter().any(|suite| suite.filter.includes(rel))
            && fallback_test_path(rel)
            && self.is_match_rel(rel)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "snapshot_files/tests.rs"]
mod tests;
