use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rules_testing::test_no_duplicate_bodies::native::{
    judge_swift, parse_swift, JudgedBodies,
};
use no_mistakes_ts_facts::fx::FxHashMap;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

/// Reads every selected Swift file before judging one, because the base class
/// of a test can be in another file.
pub(super) fn judge(
    root: &Path,
    selected: &[PathBuf],
    sources: &SourceStore,
) -> FxHashMap<PathBuf, Result<JudgedBodies, String>> {
    let parsed = selected
        .par_iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "swift")
        })
        .map(|path| {
            let parsed = sources
                .read_path(path)
                .map_err(|error| error.to_string())
                .and_then(|source| parse_swift(&source))
                .map(|(types, bodies)| (types, (relative_slash_path(root, path), bodies)));
            (path.clone(), parsed)
        })
        .collect();
    judge_swift(parsed)
}
