//! Explicit project overrides preserve runner-owned warnings, setup and deadlines.

/// A compiled-ready Jest `moduleNameMapper` entry scoped to one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleNameMapping {
    pub pattern: String,
    pub replacements: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ConfigProject<W, S, D, P> {
    pub config: Option<String>,
    /// The config the runner is started with, when that is not `config`: the list that
    /// names a Jest config with `projects` of its own. Command building reads it, and so
    /// does matching a plan's targets, which carry the command's config, back to their
    /// project. `config` stays the identity that owns tests.
    pub run_config: Option<String>,
    /// The Vitest runner source is a workspace/project-array file and must be
    /// passed with `--workspace` rather than `--config`.
    pub workspace: bool,
    pub policy_name: Option<String>,
    pub runner_project_arg: Option<String>,
    /// Relative-to-root directory this project globs (its testDir / project
    /// root). `None` for explicit-policy projects, which are never dominated by
    /// config-scoped ownership filtering.
    pub scope: Option<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// True when the project is kept only for config/policy identity because its
    /// effective test directory could not be resolved statically.
    pub directory_fallback: Option<Box<P>>,
    /// Static runner matcher uncertainty retained for every consumer of this project.
    pub matcher_warnings: Vec<W>,
    /// Setup modules statically declared for this effective project.
    pub vitest_setup: Vec<S>,
    pub vitest_concurrent: bool,
    pub declared_deadlines: D,
    /// Project-scoped Jest `moduleNameMapper` rules with `<rootDir>` expanded.
    pub module_name_mapper: Vec<ModuleNameMapping>,
}

impl<W, S, D, P> ConfigProject<W, S, D, P> {
    /// The config that a runner command names.
    pub fn command_config(&self) -> Option<&str> {
        self.run_config.as_deref().or(self.config.as_deref())
    }
}

#[cfg(test)]
mod tests;

pub fn merge_explicit_project<W, S, D, P>(
    projects: &mut Vec<ConfigProject<W, S, D, P>>,
    project: ConfigProject<W, S, D, P>,
) {
    let Some(existing) = projects
        .iter_mut()
        .find(|existing| existing.policy_name.as_deref() == project.policy_name.as_deref())
    else {
        projects.push(project);
        return;
    };

    if project.config.is_some() {
        existing.config = project.config;
        existing.run_config = project.run_config;
    }
    if project.runner_project_arg.is_some() {
        existing.runner_project_arg = project.runner_project_arg;
    }
    if project.scope.is_some() {
        existing.scope = project.scope;
    }
    if !project.include.is_empty() {
        existing.include = project.include;
        existing.exclude = project.exclude;
    } else if !project.exclude.is_empty() {
        existing.exclude = project.exclude;
    }
}
