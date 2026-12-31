use crate::tests::prepared_plan::revisions::{RevisionRead, RevisionSources};
use no_mistakes::codebase::lang_frontends::{
    go_file_matches_build, go_filename_matches_build, go_header_matches_build,
};
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::schema::NoMistakesConfig;
use std::path::Path;

pub(super) enum GoBuildFallback {
    Normal,
    Skip,
    ForceFallback,
}

/// Skip fallback for a build-excluded Go file only when it was already excluded
/// (by filename, by `--base` header, or newly added as excluded). When `--base`
/// shows it previously compiled or cannot be read, keep fallback so removals
/// from the build still run package tests — including `*_test.go` helpers.
pub(super) fn classify(
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
    sources: &SourceStore,
    revisions: Option<&RevisionSources>,
) -> GoBuildFallback {
    let Some(build) = config.tests.go.build.as_ref() else {
        return GoBuildFallback::Normal;
    };
    if !rel.ends_with(".go") || !super::rules::under_roots(rel, &config.tests.go.modules) {
        return GoBuildFallback::Normal;
    }
    let path = no_mistakes::config::resolve(root, Path::new(rel));
    if go_file_matches_build(&path, build, sources) != Some(false) {
        return GoBuildFallback::Normal;
    }
    if !go_filename_matches_build(&path, build) {
        return GoBuildFallback::Skip;
    }
    let Some(revisions) = revisions.filter(|rev| rev.base_name().is_some()) else {
        return GoBuildFallback::Skip;
    };
    match revisions.read_base_state(&path) {
        RevisionRead::Present(old) => {
            if go_header_matches_build(&old, build) == Some(false) {
                GoBuildFallback::Skip
            } else {
                GoBuildFallback::ForceFallback
            }
        }
        RevisionRead::Absent => GoBuildFallback::Skip,
        RevisionRead::MissingRef | RevisionRead::Failed => GoBuildFallback::ForceFallback,
    }
}
