use super::{configured_project, exact_project};
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::NoMistakesConfig;
use crate::integration_tests::runner_config::{
    ParsedRunnerConfigs, PreparedIntegrationRunnerConfigs,
};
use crate::integration_tests::types::Framework;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The unread Vitest configs that can hide tests of an integration suite. A suite
/// with its own `include` does not depend on a Vitest config.
pub(in crate::integration_tests) fn unread_vitest_configs(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &PreparedIntegrationRunnerConfigs,
    parsed: &ParsedRunnerConfigs,
    shared: &CheckFactMap,
) -> Result<BTreeMap<PathBuf, u32>> {
    let projects = parsed.projects_for(plan, Framework::Vitest)?;
    for (name, policy) in &config.tests.vitest.projects {
        if policy.integration_suites.is_empty() || configured_project(root, name, policy).is_some()
        {
            continue;
        }
        let project = exact_project(Framework::Vitest, name, &projects)?;
        if !project.unproven_include.is_empty() {
            return Ok(shared
                .integration_runner_configs
                .values()
                .flat_map(|facts| facts.unresolved_vitest.clone())
                .collect());
        }
    }
    Ok(BTreeMap::new())
}
