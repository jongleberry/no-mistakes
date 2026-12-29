use super::{push, push_list, push_opt, Field, Kind, Ref};
use crate::config::v2::NoMistakesConfig;
use crate::integration_tests::project_config::is_config_glob;

pub(super) fn collect(config: &NoMistakesConfig, refs: &mut Vec<Ref>, origins: bool) {
    let tests = Field::new("tests", origins);
    for (field, value) in runner_configs(config, origins) {
        if !is_config_glob(&value) {
            push(refs, field, Kind::File, &value);
        }
    }
    let playwright = &config.tests.playwright;
    let field = tests.key("playwright");
    for (index, root) in playwright.selector_roots.iter().enumerate() {
        push(
            refs,
            field.key("selectorRoots").index(index),
            Kind::Directory,
            root,
        );
    }
    push_opt(
        refs,
        field.key("frontendRoot"),
        Kind::Directory,
        playwright.frontend_root.as_deref(),
    );
    push_list(
        refs,
        tests.key("storybook").key("configs"),
        Kind::File,
        &config.tests.storybook.configs,
    );
    for (index, package) in config.tests.swift.packages.iter().enumerate() {
        push(
            refs,
            tests.key("swift").key("packages").index(index),
            Kind::Directory,
            package,
        );
    }
}

fn runner_configs(
    config: &NoMistakesConfig,
    origins: bool,
) -> impl Iterator<Item = (Field, String)> + '_ {
    let tests = &config.tests;
    [
        ("bun", &tests.bun.configs),
        ("playwright", &tests.playwright.configs),
        ("vitest", &tests.vitest.configs),
        ("jest", &tests.jest.configs),
    ]
    .into_iter()
    .filter_map(|(runner, values)| Some((runner, values.as_ref()?.values())))
    .flat_map(move |(runner, values)| {
        let field = Field::new("tests", origins).key(runner).key("configs");
        values
            .into_iter()
            .enumerate()
            .map(move |(index, value)| (field.index(index), value))
    })
}

// Runner globs can legitimately be empty before a package is added. Keep them
// visible to reference consumers and report empty matches as analysis warnings.
pub(in crate::codebase::rules::no_mistakes_config) fn runner_globs(
    config: &NoMistakesConfig,
    origins: bool,
) -> impl Iterator<Item = (Field, String)> + '_ {
    runner_configs(config, origins).filter(|(_, value)| is_config_glob(value))
}
