use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::integration_tests::project_config::prefix_globs;
use std::path::Path;

pub(super) fn materialize_patterns(
    root: &Path,
    test_dir: &Path,
    patterns: &Patterns,
    visible: &crate::fx::PathSet,
    include: bool,
) -> Vec<String> {
    let mut globs = patterns.globs.clone();
    if include && !patterns.warnings.is_empty() {
        // Reserve index zero for discovery only. Later matches prove inclusion.
        globs.insert(0, "**/*".to_string());
    }
    let mut result = prefix_globs(root, test_dir, &globs);
    if patterns.regexes.is_empty() {
        return result;
    }
    let mut matched = visible
        .iter()
        .filter(|path| path.starts_with(test_dir) && patterns.regex_matches(path))
        .map(|path| globset::escape(&crate::codebase::ts_source::relative_slash_path(root, path)))
        .collect::<Vec<_>>();
    matched.sort();
    result.extend(matched);
    result
}
