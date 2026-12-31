use super::{test_config, ConfigProject, ConfigProjectInput, Result};

pub(in crate::integration_tests) fn load_vitest_json_projects(
    input: ConfigProjectInput<'_>,
    mapped: Option<&std::path::Path>,
) -> Result<Vec<ConfigProject>> {
    let ConfigProjectInput {
        root,
        raw,
        path,
        source,
        config_dir,
        resolver,
        ..
    } = input;
    let parsed = test_config::vitest::parse_json_with_resolver(
        source, path, config_dir, root, resolver, mapped,
    )?;
    Ok(parsed
        .into_iter()
        .map(|mut project| {
            project.config = Some(raw.to_string());
            project.workspace = true;
            project
        })
        .collect())
}

pub(in crate::integration_tests) fn load_jest_json_projects(
    input: &ConfigProjectInput<'_>,
    visible_files: &crate::fx::PathSet,
) -> Result<Vec<ConfigProject>> {
    test_config::jest::parse_json_rule_input(input, Some(visible_files))
}
