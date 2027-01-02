pub(super) mod deadline_evidence;
pub use deadline_evidence::*;

pub(crate) use crate::codebase::testing_analysis::integration::{
    AliasResourceSite, AnyFolder, CallTarget, DeadlineDeclaration, DeadlineInheritance,
    DeadlineUnknownReason, DeadlineValue, DeclaredDeadlines, FileAnalysis, FunctionInfo,
    FunctionKey, ImportBinding, ImportedName, ModuleNameMapping, TestCase, UnreadJestOption,
};
#[doc(hidden)]
pub use crate::codebase::testing_analysis::integration::{
    ConfigProject, Framework, JestMatchers, UnreadJestReason, UnreadVitestAlias,
    VitestSetupDependency, VitestSetupField,
};

use serde::Serialize;

/// Why a plan cannot answer for everything a Jest config runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum JestGap {
    /// A project or matcher that cannot be read from the source.
    Unresolved,
    Setting(String),
    /// A readable callback can select fewer tests than Jest defaults.
    CallbackScope,
    /// The `projects` of a config that another config lists as a project.
    IgnoredProjects,
    /// `testEnvironmentOptions.customExportConditions` or the environment supplying its
    /// defaults cannot be read statically.
    ExportConditions,
    /// An inline `rootDir`, as written, that names no folder with a visible file.
    MissingRootDir(String),
    /// A config whose `projects` name only its own folder, away from the plan root: the
    /// printed `--config` does not make Jest use it.
    UnrunnableFromRoot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationFinding {
    pub framework: String,
    pub suite: String,
    pub file: String,
    pub line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_name: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub describe_path: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integration: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub(super) struct Suite {
    pub framework: Framework,
    pub name: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub policy: EffectiveIntegrationPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum EffectiveIntegrationPolicy {
    AllowedIntegrations { integrations: Vec<String> },
}
