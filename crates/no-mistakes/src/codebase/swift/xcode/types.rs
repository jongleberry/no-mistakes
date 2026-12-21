use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Structured diagnostic for an Xcode project, workspace, or test plan that
/// could not be read, parsed, or fully resolved.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SwiftXcodeDiagnostic {
    pub path: PathBuf,
    pub message: String,
}

/// Xcode-specific metadata attached to a `SwiftPackageFacts` entry produced
/// from an `.xcodeproj` (directly or via an `.xcworkspace`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SwiftXcodeOrigin {
    /// The container passed to `xcodebuild test` (`.xcodeproj` or `.xcworkspace`).
    pub container_path: PathBuf,
    /// True when `container_path` is an `.xcworkspace`, false for `.xcodeproj`.
    pub is_workspace: bool,
    /// The `.xcodeproj` directory itself.
    pub project_path: PathBuf,
    /// Scheme name for `xcodebuild test -scheme <scheme>`.
    pub scheme: Option<String>,
    /// Optional test plan name for `xcodebuild test -testPlan <name>`.
    pub test_plan: Option<String>,
    /// Test targets explicitly disabled (`enabled: false`) by a bound `.xctestplan`.
    pub disabled_test_targets: BTreeSet<String>,
    /// Test targets explicitly enabled by a bound `.xctestplan`.
    pub plan_enabled_test_targets: BTreeSet<String>,
    /// Whether any target entry in a bound `.xctestplan` applied to this container.
    pub plan_has_container_targets: bool,
    /// Whether a bound `.xctestplan` was loaded for this container.
    pub has_test_plan: bool,
}

impl SwiftXcodeOrigin {
    /// Returns true when the bound `.xctestplan` disables or omits `name`.
    pub(crate) fn is_test_target_disabled(&self, name: &str) -> bool {
        self.disabled_test_targets.contains(name)
            || (self.has_test_plan
                && self.plan_has_container_targets
                && !self.plan_enabled_test_targets.contains(name))
    }
}

/// Parsed `.xctestplan` JSON structure.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParsedXcodeTestPlan {
    pub path: PathBuf,
    pub name: String,
    pub targets: Vec<XcodeTestPlanTarget>,
}

/// One `testTargets` entry from an `.xctestplan`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct XcodeTestPlanTarget {
    pub container_path: Option<PathBuf>,
    pub name: String,
    pub identifier: Option<String>,
    pub enabled: bool,
    pub skipped_tests: Vec<String>,
    pub selected_tests: Vec<String>,
}

/// Cross-project target dependencies discovered inside a `project.pbxproj`.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParsedPbxProject {
    pub project_path: PathBuf,
    pub pbxproj_path: PathBuf,
    pub project_root: PathBuf,
    pub targets: BTreeMap<String, crate::codebase::swift::SwiftTargetFacts>,
    pub local_package_paths: Vec<String>,
    pub local_package_bindings: BTreeMap<String, String>,
    pub cross_project_deps: Vec<(String, PathBuf, String)>,
}
