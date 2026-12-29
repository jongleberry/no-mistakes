use super::schema::NoMistakesConfig;
use crate::config::source_locations::ConfigPath;
use anyhow::Result;
use no_mistakes_rule_kernel::config::postgres::RuntimeTableDeclaration;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub type RuleOptionLocationLookup<'a> = &'a dyn Fn(&ConfigPath) -> Option<(PathBuf, usize)>;

pub struct ConfigValidationHooks {
    pub configurable_rule_ids: fn() -> &'static [&'static str],
    pub validate_rule_options:
        fn(&Path, &Path, &NoMistakesConfig, RuleOptionLocationLookup<'_>) -> Result<()>,
    pub validate_runtime_tables: fn(&[RuntimeTableDeclaration]) -> Result<()>,
}

static HOOKS: OnceLock<&'static ConfigValidationHooks> = OnceLock::new();

/// Register process-wide config validation hooks (first registration wins).
pub fn register_validation_hooks(hooks: &'static ConfigValidationHooks) {
    let _ = HOOKS.set(hooks);
}

pub(crate) fn configurable_rule_ids() -> Option<&'static [&'static str]> {
    configurable_rule_ids_with(HOOKS.get().copied())
}

fn configurable_rule_ids_with(
    hooks: Option<&'static ConfigValidationHooks>,
) -> Option<&'static [&'static str]> {
    hooks.map(|hooks| (hooks.configurable_rule_ids)())
}

pub(crate) fn validate_rule_options(
    root: &Path,
    config_path: &Path,
    config: &NoMistakesConfig,
    location: RuleOptionLocationLookup<'_>,
) -> Result<()> {
    validate_rule_options_with(HOOKS.get().copied(), root, config_path, config, location)
}

fn validate_rule_options_with(
    hooks: Option<&ConfigValidationHooks>,
    root: &Path,
    config_path: &Path,
    config: &NoMistakesConfig,
    location: RuleOptionLocationLookup<'_>,
) -> Result<()> {
    match hooks {
        Some(hooks) => (hooks.validate_rule_options)(root, config_path, config, location),
        None => Ok(()),
    }
}

pub(crate) fn validate_runtime_tables(declarations: &[RuntimeTableDeclaration]) -> Result<()> {
    validate_runtime_tables_with(HOOKS.get().copied(), declarations)
}

fn validate_runtime_tables_with(
    hooks: Option<&ConfigValidationHooks>,
    declarations: &[RuntimeTableDeclaration],
) -> Result<()> {
    match hooks {
        Some(hooks) => (hooks.validate_runtime_tables)(declarations),
        None => Ok(()),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
