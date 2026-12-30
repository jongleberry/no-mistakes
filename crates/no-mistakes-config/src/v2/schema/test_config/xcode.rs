use serde::{Deserialize, Serialize};

/// Opt-in Xcode project, workspace, and test plan configuration under `tests.swift.xcode`.
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct XcodeConfig {
    /// Explicit `.xcodeproj` containers relative to the repository root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<XcodeContainerConfig>,
    /// Explicit `.xcworkspace` containers relative to the repository root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workspaces: Vec<XcodeContainerConfig>,
    /// Explicit `.xctestplan` files relative to the repository root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub test_plans: Vec<String>,
}

impl XcodeConfig {
    pub fn is_empty(&self) -> bool {
        self.projects.is_empty() && self.workspaces.is_empty() && self.test_plans.is_empty()
    }
}

/// One declared `.xcodeproj` or `.xcworkspace` container.
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XcodeContainerConfig {
    /// Path to `.xcodeproj` or `.xcworkspace`, relative to the repository root.
    pub path: String,
    /// Optional Xcode scheme name for `xcodebuild test -scheme <scheme>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    /// Optional test plan name or path for `xcodebuild test -testPlan <name>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_plan: Option<String>,
}
