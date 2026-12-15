mod deadlines;
mod runner_config;
mod vitest_setup;

pub(crate) use deadlines::{
    DeadlineDeclaration, DeadlineInheritance, DeadlineUnknownReason, DeadlineValue,
    DeclaredDeadlines,
};
#[doc(hidden)]
pub use runner_config::PreparedIntegrationRunnerConfigs;
pub(crate) use runner_config::{
    ProjectResult, RunnerConfigFactPlan, RunnerConfigFileFacts, RunnerConfigSpec,
};
pub(crate) use vitest_setup::{VitestSetupDependency, VitestSetupField};

use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Framework {
    Dotnet,
    Playwright,
    Vitest,
    Swift,
    Python,
    Go,
    Cargo,
    Rails,
    Php,
    Java,
    Kotlin,
    Elixir,
    Dart,
    Jest,
}

impl Framework {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Dotnet => "dotnet",
            Self::Playwright => "playwright",
            Self::Vitest => "vitest",
            Self::Swift => "swift",
            Self::Python => "python",
            Self::Go => "go",
            Self::Cargo => "cargo",
            Self::Rails => "rails",
            Self::Php => "php",
            Self::Java => "java",
            Self::Kotlin => "kotlin",
            Self::Elixir => "elixir",
            Self::Dart => "dart",
            Self::Jest => "jest",
        }
    }

    pub(crate) fn has_js_runner_config(self) -> bool {
        matches!(self, Self::Playwright | Self::Vitest | Self::Jest)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestCase {
    pub(crate) name: Option<String>,
    pub(crate) describe_path: Vec<String>,
    pub(crate) function_key: FunctionKey,
    pub(crate) line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct FunctionKey {
    pub(crate) file: PathBuf,
    pub(crate) name: String,
}

#[derive(Debug, Clone)]
pub(crate) struct FunctionInfo {
    pub(crate) integration: Option<String>,
    pub(crate) calls: Vec<CallTarget>,
}

#[derive(Debug, Clone)]
pub(crate) enum CallTarget {
    Local(String),
    Imported { local: String },
    Namespace { namespace: String, member: String },
}

#[derive(Debug, Clone)]
pub(crate) struct ImportBinding {
    pub(crate) source: String,
    pub(crate) imported: ImportedName,
}

#[derive(Debug, Clone)]
pub(crate) enum ImportedName {
    Named(String),
    Default,
    Namespace,
}

#[derive(Clone, Default)]
pub(crate) struct FileAnalysis {
    pub(crate) imports: HashMap<String, ImportBinding>,
    pub(crate) exports: HashMap<String, String>,
    pub(crate) functions: HashMap<String, FunctionInfo>,
    pub(crate) tests: Vec<TestCase>,
}

#[derive(Debug, Clone)]
pub(crate) struct ConfigProject {
    pub(crate) config: Option<String>,
    /// The Vitest runner source is a workspace/project-array file and must be
    /// passed with `--workspace` rather than `--config`.
    pub(crate) workspace: bool,
    pub(crate) policy_name: Option<String>,
    pub(crate) runner_project_arg: Option<String>,
    /// Relative-to-root directory this project globs (its testDir / project
    /// root). `None` for explicit-policy projects, which are never dominated by
    /// config-scoped ownership filtering.
    pub(crate) scope: Option<String>,
    pub(crate) include: Vec<String>,
    pub(crate) exclude: Vec<String>,
    /// True when the project is kept only for config/policy identity because its
    /// effective test directory could not be resolved statically.
    pub(crate) unresolved_directory: bool,
    /// Static runner matcher uncertainty retained for every consumer of this project.
    pub(crate) matcher_warnings:
        Vec<crate::codebase::playwright_facts::test_patterns::PatternWarning>,
    /// Vitest setup modules statically declared for this effective project.
    /// Other runners always leave this empty.
    pub(crate) vitest_setup: Vec<VitestSetupDependency>,
    pub(crate) vitest_concurrent: bool,
    pub(crate) declared_deadlines: DeclaredDeadlines,
}
