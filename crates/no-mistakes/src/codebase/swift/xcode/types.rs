use super::test_plan_filter::XcodeTargetTestFilter;
use crate::codebase::ts_resolver::normalize_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Structured diagnostic for an Xcode project, workspace, or test plan that
/// could not be read, parsed, or fully resolved.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SwiftXcodeDiagnostic {
    pub path: PathBuf,
    pub message: String,
}

/// Xcode-specific metadata attached to a `SwiftPackageFacts` entry produced
/// from an `.xcodeproj` (directly or via one or more `.xcworkspace` files).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwiftXcodeOrigin {
    /// The `.xcodeproj` directory itself.
    pub project_path: PathBuf,
    /// Per-container bindings (one per configured `.xcworkspace` referencing
    /// this project, or the direct `.xcodeproj` entry when no workspace does).
    pub bindings: Vec<SwiftXcodeBinding>,
    pub(crate) has_unresolved_members: bool,
}

impl SwiftXcodeOrigin {
    /// Adds a container binding, letting workspace bindings supersede direct project ones.
    pub(crate) fn upsert_binding(&mut self, binding: SwiftXcodeBinding) {
        if binding.is_workspace {
            self.bindings.retain(|existing| existing.is_workspace);
        } else if self.bindings.iter().any(|existing| existing.is_workspace) {
            return;
        }
        let duplicate = self.bindings.iter().any(|existing| {
            existing.container_path == binding.container_path
                && existing.is_workspace == binding.is_workspace
                && existing.scheme == binding.scheme
                && existing.raw_test_plan == binding.raw_test_plan
        });
        if !duplicate {
            self.bindings.push(binding);
        }
    }
}

/// One container binding for an Xcode project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwiftXcodeBinding {
    /// The container passed to `xcodebuild test` (`.xcodeproj` or `.xcworkspace`).
    pub container_path: PathBuf,
    /// True when `container_path` is an `.xcworkspace`, false for `.xcodeproj`.
    pub is_workspace: bool,
    /// Scheme name for `xcodebuild test -scheme <scheme>`.
    pub scheme: Option<String>,
    /// Optional test plan name for `xcodebuild test -testPlan <name>`.
    pub test_plan: Option<String>,
    /// Raw configured `testPlan` value before normalization (may be a path).
    pub raw_test_plan: Option<String>,
    /// Test targets explicitly disabled (`enabled: false`) by a bound `.xctestplan`.
    pub disabled_test_targets: BTreeSet<String>,
    /// Test targets explicitly enabled by a bound `.xctestplan`.
    pub plan_enabled_test_targets: BTreeSet<String>,
    /// Whether unlisted targets are excluded: true when a complete bound `.xctestplan` was loaded.
    pub excludes_unlisted_targets: bool,
    /// Per-target `selectedTests` / `skippedTests` filters from the bound `.xctestplan`.
    pub target_filters: BTreeMap<String, XcodeTargetTestFilter>,
}

impl SwiftXcodeBinding {
    /// Returns true when the bound `.xctestplan` disables or omits `name`.
    pub fn is_test_target_disabled(&self, name: &str) -> bool {
        self.disabled_test_targets.contains(name)
            || (self.excludes_unlisted_targets && !self.plan_enabled_test_targets.contains(name))
            || self
                .target_filters
                .get(name)
                .is_some_and(XcodeTargetTestFilter::is_empty_selection)
    }
}

/// Parsed `.xctestplan` JSON structure.
#[derive(Debug, Clone, Default)]
pub struct ParsedXcodeTestPlan {
    pub path: PathBuf,
    pub name: String,
    pub targets: Vec<XcodeTestPlanTarget>,
    /// True when any `testTargets` entry had a blank target name or an
    /// unsupported `containerPath`; prevents excluding unlisted targets.
    pub has_incomplete_entry: bool,
}

/// Resolution state of an `.xctestplan` target's `containerPath`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestPlanContainer {
    /// Entry omitted `containerPath`, so it applies to any bound project.
    Absent,
    /// Entry used `container:<rel>`, resolved relative to the bound project or
    /// workspace's parent directory.
    ContainerRelative(String),
    /// Entry used `group:<rel>` or a bare relative path, resolved relative to
    /// the `.xctestplan` file's parent directory.
    PlanRelative(PathBuf),
    /// Entry had an unsupported `containerPath` and must not be applied.
    Unresolved,
}

impl TestPlanContainer {
    /// Returns true when this container reference points to `project_path` or
    /// `container_path` (resolving `container:` against `container_path`'s parent).
    pub(crate) fn matches_binding(&self, project_path: &Path, container_path: &Path) -> bool {
        match self {
            Self::ContainerRelative(rel) => {
                let base = container_path.parent().unwrap_or(container_path);
                let resolved = normalize_path(&base.join(rel));
                resolved == project_path || resolved == container_path
            }
            Self::PlanRelative(path) => path == project_path || path == container_path,
            Self::Absent | Self::Unresolved => false,
        }
    }

    pub(crate) fn has_container_ref(&self) -> bool {
        matches!(self, Self::ContainerRelative(_) | Self::PlanRelative(_))
    }
}

/// One `testTargets` entry from an `.xctestplan`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcodeTestPlanTarget {
    pub container_path: TestPlanContainer,
    pub name: String,
    pub identifier: Option<String>,
    pub enabled: bool,
    pub filter: XcodeTargetTestFilter,
}

/// Cross-project target dependencies discovered inside a `project.pbxproj`.
#[derive(Debug, Clone, Default)]
pub struct ParsedPbxProject {
    pub project_path: PathBuf,
    pub pbxproj_path: PathBuf,
    pub project_root: PathBuf,
    pub targets: BTreeMap<String, crate::codebase::swift::SwiftTargetFacts>,
    pub local_package_paths: Vec<String>,
    pub local_package_bindings: BTreeMap<String, String>,
    pub cross_project_deps: Vec<(String, PathBuf, String)>,
    pub(crate) has_unresolved_members: bool,
}
