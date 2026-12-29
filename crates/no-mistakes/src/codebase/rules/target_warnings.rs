//! Non-failing `check` warnings for rule entries that select nothing.
use super::{integration_test_no_mocks, validate_options::ASSERT_NO_FETCH};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::source_locations::ConfigPath;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

/// Loads the runner projects that rule entries name. Warns about unknown names
/// and about an `assert-no-fetch` entry while that check is off.
pub fn prepare_runner_projects(
    root: &Path,
    config: &mut NoMistakesConfig,
    visible: &[PathBuf],
    sources: &std::sync::Arc<SourceStore>,
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
) {
    let projects = crate::integration_tests::runner_config::with_request_sources(
        std::sync::Arc::clone(sources),
        || integration_test_no_mocks::runner_projects(root, config, visible, tsconfig),
    );
    config.runner_projects.set(projects);
    let mut warnings = Vec::new();
    for (index, rule) in config.rule_application_entries(integration_test_no_mocks::RULE_ID) {
        let entry = ConfigPath::default().key("rules").index(index);
        for (runner, position, name) in integration_test_no_mocks::unknown_projects(config, rule) {
            let path = entry.clone().key("tests").key(runner).index(position);
            let place = location(root, config, sources, path, &entry);
            warnings.push(format!(
                "{place}: rules[{index}] ({}) names the {runner} project `{name}`, which is not in `tests.{runner}.projects` or in a {runner} config that could be read, so it selects no files; fix the name or declare the project",
                rule.rule
            ));
        }
    }
    if !crate::react_traits::prepare_check_from_loaded_config(config, false).enabled() {
        for (index, rule) in config.rules.iter().enumerate() {
            if rule.enabled && rule.rule == ASSERT_NO_FETCH {
                let entry = ConfigPath::default().key("rules").index(index);
                let place = location(root, config, sources, entry.clone(), &entry);
                warnings.push(format!(
                    "{place}: rules[{index}] ({ASSERT_NO_FETCH}) does nothing while `reactTraits.assertNoFetch` is off; set it to `true` or remove the entry"
                ));
            }
        }
    }
    config.analysis_warnings.extend(warnings);
}

fn location(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    mut path: ConfigPath,
    entry: &ConfigPath,
) -> String {
    loop {
        let (file, local) = match config.config_provenance.origin(&path) {
            Some((file, local)) => (Some(file), local),
            None => (config.loaded_config_path.0.as_deref(), path.clone()),
        };
        let Some(file) = file else {
            return ".no-mistakes.yml:1".to_string();
        };
        let line = sources
            .config_locations(file)
            .and_then(|locations| locations.line(&local));
        if line.is_some() || path == *entry {
            let line = line.unwrap_or(1);
            return format!("{}:{line}", relative_slash_path(root, file));
        }
        path.pop();
    }
}
