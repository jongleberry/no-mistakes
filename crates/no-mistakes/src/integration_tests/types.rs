pub(super) mod deadline_evidence;
pub use deadline_evidence::*;

pub(crate) use crate::codebase::testing_analysis::integration::{
    CallTarget, ConfigProject, DeadlineDeclaration, DeadlineInheritance, DeadlineUnknownReason,
    DeadlineValue, DeclaredDeadlines, FileAnalysis, Framework, FunctionInfo, FunctionKey,
    ImportBinding, ImportedName, ModuleNameMapping, TestCase, VitestSetupDependency,
    VitestSetupField,
};

use serde::Serialize;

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
