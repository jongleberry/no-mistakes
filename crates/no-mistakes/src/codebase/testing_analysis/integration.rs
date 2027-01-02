mod deadlines;
mod runner_config;
mod vitest_setup;

#[doc(hidden)]
pub use deadlines::DeclaredDeadlines;
pub(crate) use deadlines::{
    DeadlineDeclaration, DeadlineInheritance, DeadlineUnknownReason, DeadlineValue,
};
#[doc(hidden)]
pub use runner_config::PreparedIntegrationRunnerConfigs;
pub(crate) use runner_config::{ProjectResult, RunnerConfigFactPlan, RunnerConfigSpec};
#[doc(hidden)]
pub use runner_config::{RunnerConfigFileFacts, WrittenPatterns};
#[doc(hidden)]
pub use vitest_setup::{VitestSetupDependency, VitestSetupField};

use std::collections::HashMap;
use std::path::PathBuf;

#[doc(hidden)]
pub use super::runner::TestRunner as Framework;

impl Framework {
    pub(crate) fn has_js_runner_config(self) -> bool {
        matches!(
            self,
            Self::Playwright | Self::Vitest | Self::Jest | Self::Bun | Self::Node
        )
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

pub(crate) use no_mistakes_testing_engine::vitest_project_merge::{
    AliasResourceSite, AnyFolder, ModuleNameMapping, UnreadJestOption,
};
#[doc(hidden)]
pub use no_mistakes_testing_engine::vitest_project_merge::{
    JestMatchers, UnreadJestReason, UnreadVitestAlias,
};

#[doc(hidden)]
pub type ConfigProject = no_mistakes_testing_engine::vitest_project_merge::ConfigProject<
    crate::codebase::playwright_facts::test_patterns::PatternWarning,
    VitestSetupDependency,
    DeclaredDeadlines,
    DirectoryFallback,
>;

#[derive(Debug, Clone)]
#[doc(hidden)]
pub struct DirectoryFallback {
    pub(crate) names_complete: bool,
    pub(crate) patterns: crate::codebase::playwright_facts::test_patterns::PatternOptions,
}

/// Ownership uses the runner's matchers, while discovery may retain extra
/// candidates. Both views come from the same parse of the project list.
#[derive(Default)]
pub(crate) struct PlaywrightSelection {
    pub(crate) root: PathBuf,
    pub(crate) unknown: bool,
    pub(crate) projects: Vec<PlaywrightSelectionProject>,
}

pub(crate) struct PlaywrightSelectionProject {
    pub(crate) name: Option<String>,
    pub(crate) directory: Option<PathBuf>,
    pub(crate) patterns: crate::codebase::playwright_facts::test_patterns::PatternOptions,
}
