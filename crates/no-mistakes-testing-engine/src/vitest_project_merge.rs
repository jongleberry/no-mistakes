//! Explicit project overrides preserve runner-owned warnings, setup and deadlines.

mod conditions;
pub use conditions::{
    JestCustomExportConditions, JestEnvironmentSetting, JestEnvironmentSettings, RuntimeAliases,
    UnreadVitestAlias, VitestConditions,
};
mod run_config;
pub use run_config::{RunConfig, TestTransformMap, TransformInputs};

mod mapping;
pub use mapping::{AliasReplacement, AliasResourceSite, ModuleNameMapping};
mod extensions;
pub use extensions::ModuleExtensions;

/// What rules read from one Jest project. The `include` of the project itself is wider
/// when an option cannot be read, so that a test plan misses nothing.
#[derive(Debug, Clone, Default)]
pub struct JestMatchers {
    pub transform_inputs: TestTransformMap,
    /// Known keys with runtime replacements. None means the keys are unknown too.
    pub unread_mapper_patterns: Option<Vec<String>>,
    pub module_extensions: ModuleExtensions,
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
    /// Project-wide filename guesses displaced by a proven test.dir.
    pub displaced_defaults: Vec<String>,
    /// The owning root can also contain tests named only by a runtime pattern.
    pub runtime_include: bool,
    pub include: Vec<String>,
    /// Only the exclusions that hold below every folder.
    pub exclude: Vec<String>,
}

/// An independently collected suite with its own exclusions.
#[derive(Debug, Clone)]
pub struct SuitePatterns {
    /// Whether plain Vitest runs this suite without a mode flag.
    pub runs_by_default: bool,
    /// Runtime includes when discovery also accepts files by directory alone.
    pub runtime_include: Option<Vec<String>>,
    /// The config and suite whose collection patterns were only partly readable.
    pub unresolved: Option<(String, &'static str)>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ConfigProject<W, S, D, P> {
    pub config: Option<String>,
    pub run_config: Option<RunConfig>,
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
    pub vitest_conditions: VitestConditions,
    /// Written Jest environment inputs, for per-file docblock merging.
    pub jest_environment: JestEnvironmentSettings,
    pub runtime_aliases: RuntimeAliases,
    pub unread_vitest_aliases: Vec<UnreadVitestAlias>,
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
            vitest_conditions: Default::default(),
            jest_environment: Default::default(),
            runtime_aliases: Default::default(),
            unread_vitest_aliases: Vec::new(),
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
