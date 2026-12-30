use super::{options, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes_core::codebase::{config::InferredRoots, rules};
use no_mistakes_core::config::v2::schema::RuleDef;

pub(super) fn application_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    options: &options::Options,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let mut selected = super::application_files_with_inferred(
        root,
        config,
        rule,
        options,
        files,
        &mut Default::default(),
    )?;
    // A supported path still satisfies the selector when its directives are
    // disabled. Only fact collection and finding projection skip those files.
    selected.retain(|path| super::source_comments::enabled(path, options));
    Ok(selected)
}

pub(super) fn roots(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    inferred: &mut InferredRoots,
) -> Vec<PathBuf> {
    rules::target_roots_with_inferred(root, config, rule, inferred)
        .iter()
        .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(path))
        .collect()
}
