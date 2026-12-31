use crate::tests::config_invalidation::apply_unified_hunks;
use crate::tests::diff_parser::{DiffFile, DiffFileStatus};
use crate::tests::prepared_plan::revisions::{RevisionRead, RevisionSources};
use no_mistakes::codebase::lang_frontends::{
    go_file_matches_build, go_filename_matches_build, go_header_matches_build, GoModuleBoundaries,
};
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::schema::{GoBuild, NoMistakesConfig};
use std::path::Path;

#[derive(Clone, Copy, Default)]
pub(in crate::tests::configured_plan) struct ChangeHistory<'a> {
    pub(in crate::tests::configured_plan) go_module_boundaries: Option<&'a GoModuleBoundaries>,
    pub(in crate::tests::configured_plan) revisions: Option<&'a RevisionSources>,
    pub(in crate::tests::configured_plan) diff_files: &'a [DiffFile],
}

pub(super) enum GoBuildFallback {
    Normal,
    Skip,
    ForceFallback,
}

/// Skip fallback for a build-excluded Go file only when it was already excluded
/// (by filename, by `--base` header, by unified diff before-state, or newly added
/// as excluded). When prior state shows it previously compiled or cannot be read,
/// keep fallback so removals from the build still run package tests — including
/// `*_test.go` helpers.
pub(super) fn classify(
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
    sources: &SourceStore,
    history: ChangeHistory<'_>,
    diff_path: Option<&Path>,
) -> GoBuildFallback {
    let path = no_mistakes::config::resolve(root, Path::new(rel));
    let owned = history.go_module_boundaries.map_or_else(
        || {
            let visible = sources.inventory().paths();
            GoModuleBoundaries::from_sources(root, &config.tests.go.modules, &visible, sources)
                .contains(&path)
        },
        |boundaries| boundaries.contains(&path),
    );
    if !owned {
        return GoBuildFallback::Skip;
    }
    let Some(build) = config.tests.go.build.as_ref() else {
        return GoBuildFallback::Normal;
    };
    if !rel.ends_with(".go") || !super::rules::under_roots(rel, &config.tests.go.modules) {
        return GoBuildFallback::Normal;
    }
    if go_file_matches_build(&path, build, sources) != Some(false) {
        return GoBuildFallback::Normal;
    }
    if !go_filename_matches_build(&path, build) {
        return GoBuildFallback::Skip;
    }
    if let Some(revisions) = history.revisions.filter(|rev| rev.base_name().is_some()) {
        return match revisions.read_base_state(&path) {
            RevisionRead::Present(old) => {
                if go_header_matches_build(&old, build) == Some(false) {
                    GoBuildFallback::Skip
                } else {
                    GoBuildFallback::ForceFallback
                }
            }
            RevisionRead::Absent => GoBuildFallback::Skip,
            RevisionRead::MissingRef | RevisionRead::Failed => GoBuildFallback::ForceFallback,
        };
    }
    let Some(diff) = find_diff(history.diff_files, &path, diff_path) else {
        return GoBuildFallback::Skip;
    };
    classify_from_diff(&path, diff, build, sources)
}

fn find_diff<'a>(
    diff_files: &'a [DiffFile],
    path: &Path,
    fallback_path: Option<&Path>,
) -> Option<&'a DiffFile> {
    let target = normalize_path(path);
    if let Some(found) = diff_files
        .iter()
        .find(|df| normalize_path(&df.path) == target)
    {
        return Some(found);
    }
    let fallback = fallback_path.map(normalize_path)?;
    diff_files
        .iter()
        .find(|df| normalize_path(&df.path) == fallback)
}

fn classify_from_diff(
    path: &Path,
    diff: &DiffFile,
    build: &GoBuild,
    sources: &SourceStore,
) -> GoBuildFallback {
    match diff.status {
        DiffFileStatus::Added | DiffFileStatus::Copied => GoBuildFallback::Skip,
        DiffFileStatus::Deleted => GoBuildFallback::ForceFallback,
        DiffFileStatus::Renamed => {
            if diff
                .old_path
                .as_ref()
                .is_some_and(|old| !go_filename_matches_build(old, build))
            {
                return GoBuildFallback::Skip;
            }
            if diff.hunks.is_empty() {
                return if diff.old_path.is_some() {
                    GoBuildFallback::Skip
                } else {
                    GoBuildFallback::ForceFallback
                };
            }
            classify_from_hunks(path, diff, build, sources)
        }
        DiffFileStatus::Modified => classify_from_hunks(path, diff, build, sources),
    }
}

fn classify_from_hunks(
    path: &Path,
    diff: &DiffFile,
    build: &GoBuild,
    sources: &SourceStore,
) -> GoBuildFallback {
    if diff.hunks.is_empty() {
        return GoBuildFallback::ForceFallback;
    }
    // `go_file_matches_build` already read `path` and returned `Some(false)`.
    let Some(current) = no_mistakes_rule_kernel::source_access::reread_source(sources, path) else {
        return GoBuildFallback::ForceFallback;
    };
    let normalized = if current.contains("\r\n") {
        std::borrow::Cow::Owned(current.replace("\r\n", "\n"))
    } else {
        std::borrow::Cow::Borrowed(current.as_ref())
    };
    match apply_unified_hunks(&normalized, diff, true) {
        Ok(before) => {
            if go_header_matches_build(&before, build) == Some(false) {
                GoBuildFallback::Skip
            } else {
                GoBuildFallback::ForceFallback
            }
        }
        Err(_) => GoBuildFallback::ForceFallback,
    }
}
