use super::types::{ParsedOptions, TestProject};
use std::path::Path;

mod browser_setting;
mod browser_settings;
mod conditional;
mod devices;
mod unreadable;
mod written_urls;
pub use browser_setting::BrowserSetting;
pub use browser_settings::read_browser_settings;
pub use conditional::{omitted_spread_starts, spread_omits_key};
pub use devices::DeviceNames;
pub use unreadable::collect_unreadable;
pub use written_urls::{project_use_urls, supplied_urls, written_urls};

pub const DEFAULT_TEST_MATCH: &[&str] = &[
    "**/*.spec.ts",
    "**/*.spec.tsx",
    "**/*.spec.js",
    "**/*.spec.jsx",
    "**/*.spec.mts",
    "**/*.spec.cts",
    "**/*.spec.mjs",
    "**/*.spec.cjs",
    "**/*.test.ts",
    "**/*.test.tsx",
    "**/*.test.js",
    "**/*.test.jsx",
    "**/*.test.mts",
    "**/*.test.cts",
    "**/*.test.mjs",
    "**/*.test.cjs",
];
pub const DEFAULT_TEST_ID_ATTRIBUTE: &str = "data-testid";

pub fn merge_project(
    config_dir: &Path,
    root: &ParsedOptions,
    project: Option<ParsedOptions>,
) -> anyhow::Result<TestProject> {
    let project = project.unwrap_or_default();

    project.validate_directory(root)?;
    let unreadable_browser_settings = unreadable::unreadable_settings(&project, root);
    let mut test_match = project
        .test_match
        .or_else(|| root.test_match.clone())
        .unwrap_or_else(|| crate::facts::test_patterns::Patterns {
            globs: default_test_match(),
            ..Default::default()
        });
    let mut test_ignore = root.test_ignore.clone().unwrap_or_default();
    test_ignore.extend(project.test_ignore.unwrap_or_default());
    Ok(TestProject {
        name: project.name.or_else(|| root.name.clone()),
        config_dir: config_dir.to_path_buf(),
        test_dir: project
            .test_dir
            .or_else(|| root.test_dir.clone())
            .unwrap_or_else(|| ".".to_string()),
        test_match: std::mem::take(&mut test_match.globs),
        test_ignore: std::mem::take(&mut test_ignore.globs),
        uncertain_config_line: root.uncertain_config_line,
        uncertain_config_name: root.uncertain_config_name.clone(),
        pattern_options: crate::facts::test_patterns::PatternOptions {
            test_match,
            test_ignore,
        },
        base_url: project
            .base_url
            .resolve(None, root.base_url.clone().into_option()),
        // Kept as `Option`: `None` means the attribute was not statically
        // readable from the config, which lets coverage fall back to the
        // configured `selectors.testIds`. `DEFAULT_TEST_ID_ATTRIBUTE` is only
        // applied at the final resolution step (see `analysis::context`).
        test_id_attribute: project
            .test_id_attribute
            .resolve(None, root.test_id_attribute.clone().into_option()),
        unreadable_browser_settings,
    })
}

pub(super) fn parse_options<'a>(
    object: &'a oxc_ast::ast::ObjectExpression<'a>,
    source: &str,
    path: &Path,
    bindings: &std::collections::BTreeMap<String, &'a oxc_ast::ast::Expression<'a>>,
    devices: &DeviceNames,
) -> anyhow::Result<ParsedOptions> {
    use super::ast_nav::{lookup, Property};
    use super::literals::{optional_string, required_string};

    let property_expression =
        |object: &'a oxc_ast::ast::ObjectExpression<'a>, key: &str| match lookup(
            object, bindings, key,
        ) {
            Property::Value(p, _) => Some(&p.value),
            _ => None,
        };
    let directory_accessor = matches!(lookup(object, bindings, "testDir"), Property::Accessor(_))
        .then(|| path.to_owned());
    let directory = property_expression(object, "testDir")
        .map(|value| required_string(value, source, "testDir"))
        .transpose();
    let patterns = |key: &'static str| match lookup(object, bindings, key) {
        Property::Value(p, _) => Some(crate::facts::test_patterns::Patterns::parse(
            &p.value,
            source,
            path,
            key,
            p.span.start,
        )),
        Property::Unknown(span) | Property::Accessor(span) => Some(
            crate::facts::test_patterns::Patterns::opaque_spread(span, source, path, key),
        ),
        _ => None,
    };
    let (base_url, test_id_attribute) =
        read_browser_settings(object, source, bindings, devices, path);
    Ok(ParsedOptions {
        uncertain_config_line: None,
        uncertain_config_name: None,
        directory_accessor,
        name: property_expression(object, "name").and_then(|value| optional_string(value, source)),
        directory_error: directory
            .as_ref()
            .err()
            .map(|e| format!("{}: {e}", path.display())),
        test_dir: directory.ok().flatten(),
        directory_unknown: false,
        test_match: patterns("testMatch"),
        test_ignore: patterns("testIgnore"),
        base_url,
        test_id_attribute,
    })
}

pub(super) fn default_test_match() -> Vec<String> {
    DEFAULT_TEST_MATCH
        .iter()
        .map(|pattern| pattern.to_string())
        .collect()
}

pub(super) fn default_config(root: &Path) -> super::types::PlaywrightConfig {
    super::types::PlaywrightConfig {
        name: None,
        projects: vec![super::types::TestProject {
            name: None,
            config_dir: root.to_path_buf(),
            test_dir: ".".to_string(),
            test_match: default_test_match(),
            test_ignore: Vec::new(),
            uncertain_config_line: None,
            uncertain_config_name: None,
            pattern_options: Default::default(),
            base_url: None,
            // Synthesized fallback config: the attribute was not read from a real
            // Playwright config, so leave it `None` to defer to `selectors.testIds`.
            test_id_attribute: None,
            unreadable_browser_settings: Vec::new(),
        }],
    }
}

pub(super) fn missing_config_name_error(name: &str) -> anyhow::Error {
    anyhow::Error::msg(format!("no Playwright config found with name {name}"))
}

pub(super) fn validate_config_names(
    configs: &[(std::path::PathBuf, super::types::PlaywrightConfig)],
    config_name_filter: Option<&str>,
) -> anyhow::Result<()> {
    if configs.len() <= 1 && config_name_filter.is_none() {
        return Ok(());
    }

    let mut seen = std::collections::BTreeMap::new();
    for (path, config) in configs {
        let Some(name) = config.name.as_deref() else {
            anyhow::bail!(
                "Playwright config {} must define top-level name when multiple configs are analyzed or --project is used",
                path.display()
            );
        };
        if let Some(previous) = seen.insert(name.to_string(), path.display().to_string()) {
            anyhow::bail!(
                "Playwright config name {name} is duplicated by {} and {}",
                previous,
                path.display()
            );
        }
    }
    Ok(())
}
