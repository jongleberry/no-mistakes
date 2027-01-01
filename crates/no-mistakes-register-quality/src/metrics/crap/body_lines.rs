use super::{relative_slash_path, LineCoverage, Path, PathBuf, SourceStore};

pub(super) fn register(
    coverage: &mut LineCoverage,
    root: &Path,
    paths: &[PathBuf],
    sources: &SourceStore,
) {
    for path in paths {
        if !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("py" | "rb" | "php")
        ) {
            continue;
        }
        let file = relative_slash_path(root, path);
        if let Some(starts) = sources.metric_body_starts(path, &file) {
            coverage.set_body_starts(file, starts);
        }
    }
}
