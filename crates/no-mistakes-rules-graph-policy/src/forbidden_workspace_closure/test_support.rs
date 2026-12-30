use super::*;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};

pub(super) fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-workspace-closure")
            .join(name),
    )
}

pub(super) fn config(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

pub(super) fn package_files(root: &Path, files: &[&str]) -> Vec<PathBuf> {
    files.iter().map(|file| root.join(file)).collect()
}

pub(super) fn project_config(name: &str, root: &str, yaml: &str) -> NoMistakesConfig {
    let mut config = config(yaml);
    config.projects.insert(
        name.to_owned(),
        no_mistakes_core::config::v2::schema::Project {
            root: Some(root.to_owned()),
            ..Default::default()
        },
    );
    config.rules[0].scope = None;
    config.rules[0].projects = vec![name.to_owned()];
    config
}

pub(super) fn source_filter(
    root: &Path,
    config: &NoMistakesConfig,
) -> no_mistakes_core::codebase::rules::path_filter::RulePathFilter {
    no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(
        root,
        config,
        &config.rules[0],
    )
    .unwrap()
}
