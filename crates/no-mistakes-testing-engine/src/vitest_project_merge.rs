//! Explicit project overrides preserve runner-owned warnings, setup and deadlines.

/// A compiled-ready Jest `moduleNameMapper` entry scoped to one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleNameMapping {
    pub pattern: String,
    pub replacements: Vec<String>,
}

/// What rules read from one Jest project. The `include` of the project itself is wider
/// when an option cannot be read, so that a test plan misses nothing.
#[derive(Debug, Clone, Default)]
pub struct JestMatchers {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// Whether a `testMatch` or `testRegex` pattern is written, even one that cannot be
    /// compiled. Without one, tests with a default name can belong to it.
    pub names_tests: bool,
    /// The setup files that run in each test file, so not `globalSetup`.
    pub setup_files: Vec<std::path::PathBuf>,
    /// Whether another setup file is written that cannot be read or looked up.
    pub setups_unread: bool,
    /// The folder that holds all tests of the project, if it is known.
    pub folder: Option<std::path::PathBuf>,
    pub unread: Vec<UnreadJestOption>,
}

/// Why a Jest option could not be applied as written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UnreadJestReason {
    #[default]
    Unreadable,
    Assigned,
    MultipleFolders,
    UnsupportedPattern(String),
}

/// A Jest option that is written but that the parser cannot read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadJestOption {
    pub key: &'static str,
    pub path: std::path::PathBuf,
    pub line: u32,
    pub reason: UnreadJestReason,
}

/// Patterns of a Vitest config whose `root` was not read. They match below every
/// folder, so they count only for a test that no project matches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnyFolder {
    pub include: Vec<String>,
    /// Only the exclusions that hold below every folder.
    pub exclude: Vec<String>,
}

/// Runner facts that determine whether a workspace entry can execute.
#[derive(Debug, Clone, Default)]
pub enum RuntimeAliases {
    #[default]
    Absent,
    Vite(Vec<(String, String)>),
    Unknown,
}

/// An independently collected suite with its own exclusions.
#[derive(Debug, Clone)]
pub struct SuitePatterns {
    /// The config and suite whose collection patterns were only partly readable.
    pub unresolved: Option<(String, &'static str)>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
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
    /// Patterns that rules judge.
    pub include: Vec<String>,
    /// Patterns of tests that can belong to this project although its config was
    /// not fully read. One that is also in `include` is a guess that rules accept:
    /// the folder of a plain config whose `root` was not read.
    pub unproven_include: Vec<String>,
    /// Retain Playwright regular expressions for deleted test paths absent from discovery.
    pub playwright_patterns: Option<Box<P>>,
    /// Opaque entries can refer to any project name in this configuration.
    pub playwright_dependencies: Vec<Option<String>>,
    /// A runner label is still usable when a later property could rename the project.
    pub playwright_name_unresolved: bool,
    pub any_folder: AnyFolder,
    pub exclude: Vec<String>,
    /// True when the project is kept only for config/policy identity because its
    /// effective test directory could not be resolved statically.
    pub directory_fallback: Option<Box<P>>,
    /// Static runner matcher uncertainty retained for every consumer of this project.
    pub matcher_warnings: Vec<W>,
    /// Setup modules statically declared for this effective project.
    pub vitest_setup: Vec<S>,
    pub runtime_aliases: RuntimeAliases,
    /// Candidate files relative to the runner working directory and whether
    /// the effective setting is proven. Only a proven read yields an edge.
    pub playwright_storage_state: Option<(Vec<String>, bool)>,
    pub additional_suites: Vec<SuitePatterns>,
    pub vitest_concurrent: bool,
    pub declared_deadlines: D,
    /// Project-scoped Jest `moduleNameMapper` rules with `<rootDir>` expanded.
    pub module_name_mapper: Vec<ModuleNameMapping>,
    pub jest: Option<Box<JestMatchers>>,
}

impl<W, S, D: Default, P> Default for ConfigProject<W, S, D, P> {
    fn default() -> Self {
        Self {
            config: None,
            run_config: None,
            workspace: false,
            policy_name: None,
            runner_project_arg: None,
            scope: None,
            include: Vec::new(),
            unproven_include: Vec::new(),
            any_folder: AnyFolder::default(),
            exclude: Vec::new(),
            jest: None,
            directory_fallback: None,
            matcher_warnings: Vec::new(),
            vitest_setup: Vec::new(),
            runtime_aliases: Default::default(),
            playwright_storage_state: None,
            playwright_patterns: None,
            playwright_dependencies: Vec::new(),
            playwright_name_unresolved: false,
            additional_suites: Vec::new(),
            vitest_concurrent: false,
            declared_deadlines: D::default(),
            module_name_mapper: Vec::new(),
        }
    }
}

impl<W, S, D, P> ConfigProject<W, S, D, P> {
    /// The config that a runner command names.
    pub fn command_config(&self) -> Option<&str> {
        self.run_config.as_deref().or(self.config.as_deref())
    }

    /// Patterns whose tests certainly belong to this project.
    pub fn proven_include(&self) -> Vec<String> {
        let mut patterns = self.include.clone();
        patterns.retain(|pattern| !self.unproven_include.contains(pattern));
        patterns
    }

    /// Every pattern whose tests can belong to this project.
    pub fn possible_include(&self) -> Vec<String> {
        let mut patterns = self.proven_include();
        patterns.extend(self.unproven_include.iter().cloned());
        patterns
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
        existing.additional_suites = project.additional_suites;
        existing.include = project.include;
        existing.unproven_include = project.unproven_include;
        existing.any_folder = project.any_folder;
        existing.exclude = project.exclude;
    } else if !project.exclude.is_empty() {
        existing.exclude = project.exclude;
    }
}
