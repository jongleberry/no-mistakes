/// A runner may own JavaScript and TypeScript tests inside a build folder.
/// Other built-in exclusions, including fixtures, still take precedence.
#[doc(hidden)]
pub fn build_output_source(root: &Path, path: &Path) -> bool {
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| TS_JS_EXTENSIONS.contains(&ext))
    {
        return false;
    }
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let mut output = false;
    for component in relative
        .components()
        .filter_map(|part| part.as_os_str().to_str())
    {
        if BUILD_OUTPUT_SKIP_DIRS.contains(&component) {
            output = true;
        } else if SKIP_DIRS.contains(&component) {
            return false;
        }
    }
    output
}

#[doc(hidden)]
pub fn build_output_candidates<'a>(
    root: &'a Path,
    visible: &'a [PathBuf],
    skip: &[String],
) -> impl Iterator<Item = &'a PathBuf> {
    let matcher = SkipDirMatcher::from_slice(skip);
    visible
        .iter()
        .filter(move |path| build_output_source(root, path) && !matcher.matches(root, path, false))
}

#[doc(hidden)]
pub const BUILD_OUTPUT_SKIPPED: &str =
    "Tests in build-output folders are skipped. Set filesystem.followBuildOutput to true to include tests matched by the runner.";

pub(crate) const UNSCANNED_BUILD_READERS: &str =
    "Some build-output files were outside the import graph. References from those files may be missing.";

#[doc(hidden)]
pub fn build_output_candidate(
    root: &Path,
    path: &Path,
    config: &crate::config::v2::schema::FilesystemConfig,
) -> bool {
    build_output_source(root, path)
        && !is_under_configured_skip_directories(root, path, &config.skip_directories)
}
