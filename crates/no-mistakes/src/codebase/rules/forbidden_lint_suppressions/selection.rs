use super::{options, NoMistakesConfig, Path, PathBuf, Result};
use crate::codebase::{config::InferredRoots, rules};
use crate::config::v2::schema::RuleDef;

pub(super) fn application_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    options: &options::Options,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    super::application_files_with_inferred(
        root,
        config,
        rule,
        options,
        files,
        &mut Default::default(),
    )
}

pub(super) fn roots(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    inferred: &mut InferredRoots,
) -> Vec<PathBuf> {
    rules::target_roots_with_inferred(root, config, rule, inferred)
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect()
}
