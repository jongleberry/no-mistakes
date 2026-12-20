use super::{application_files, csharp, normalized_inputs, options, NoMistakesConfig, RULE_ID};
use anyhow::Result;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) fn selected(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    let mut selected = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: options::Options = rule.try_rule_options()?;
        if options.enabled("SuppressMessage") {
            let (root, files) = normalized_inputs(root, files);
            selected.extend(
                application_files(&root, config, rule, &options, &files)?
                    .into_iter()
                    .filter(|p| csharp::is_csharp_source(p)),
            );
        }
    }
    Ok(Arc::new(selected))
}
