use super::{
    is_supported_source, options, relative_slash_path, NoMistakesConfig, Path, PathBuf, Result,
    RulePathFilter,
};
use crate::codebase::rules;

// Candidate paths are shared across applications. An explicit include in
// one application must not reopen a skipped directory for an implicit scope.
pub(in crate::codebase::rules) fn application_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
    options: &options::Options,
    files: &[PathBuf],
    inferred: &mut crate::codebase::config::InferredRoots,
) -> Result<Vec<PathBuf>> {
    let matcher = options.validate()?;
    let filter = RulePathFilter::new_with_inferred(root, config, rule, inferred)?;
    let roots = rules::target_roots_with_inferred(root, config, rule, inferred)
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<Vec<_>>();
    let skip = rules::skip_dir_set(config);
    Ok(files
        .iter()
        .filter(|path| {
            is_supported_source(path)
                && filter.is_match(path)
                && matcher.is_match(&relative_slash_path(root, path))
                && (!rule.include.is_empty()
                    || rules::file_allowed_by_roots_and_skip(root, &skip, path, &roots))
        })
        .cloned()
        .collect())
}
