use super::{Language, NoMistakesConfig, Options, Path, PathBuf, RULE_ID};
use crate::fx::PathSet;
use no_mistakes_testing_engine::test_correspondence::Check;

pub(crate) fn python_source_directories(
    root: &Path,
    config: &NoMistakesConfig,
    paths: &[PathBuf],
) -> Vec<(PathSet, Vec<String>)> {
    config
        .rule_applications(RULE_ID)
        .iter()
        .filter_map(|rule| {
            let options = rule.strict_rule_options::<Options>().ok()?;
            if options.language != Language::Python || !options.checks(Check::Subject) {
                return None;
            }
            let selected = super::super::selected_rule_files(root, config, rule, paths).ok()?;
            let directories = options
                .source_directories
                .unwrap_or_else(|| vec!["src".into()]);
            Some((selected.into_iter().collect(), directories))
        })
        .collect()
}
