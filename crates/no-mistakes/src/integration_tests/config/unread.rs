use super::{configured_project, exact_project};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::NoMistakesConfig;
use crate::integration_tests::runner_config::{
    ParsedRunnerConfigs, PreparedIntegrationRunnerConfigs,
};
use crate::integration_tests::types::{ConfigProject, Framework};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The unread Vitest configs that can hide tests of an integration suite. A suite
/// with its own `include` does not depend on a Vitest config, and one whose project
/// was fully read does not depend on the other configs.
pub(in crate::integration_tests) fn unread_vitest_configs(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &PreparedIntegrationRunnerConfigs,
    parsed: &ParsedRunnerConfigs,
) -> Result<BTreeMap<PathBuf, u32>> {
    let unread = parsed.unread_vitest(plan);
    if unread.is_empty() {
        return Ok(unread);
    }
    let is_unread = |project: &ConfigProject| {
        let declared = project.config.as_ref();
        !project.unproven_include.is_empty()
            || declared.is_some_and(|path| {
                unread.contains_key(&normalize_path(&crate::config::resolve(
                    root,
                    Path::new(path),
                )))
            })
    };
    let projects = parsed.projects_for(plan, Framework::Vitest)?;
    for (name, policy) in &config.tests.vitest.projects {
        if policy.integration_suites.is_empty() || configured_project(root, name, policy).is_some()
        {
            continue;
        }
        if is_unread(exact_project(Framework::Vitest, name, &projects)?) {
            return Ok(unread);
        }
    }
    Ok(BTreeMap::new())
}
