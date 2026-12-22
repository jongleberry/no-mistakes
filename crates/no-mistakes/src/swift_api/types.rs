use crate::codebase::swift::SwiftFactMap;
use serde::Serialize;
use std::path::Path;

/// One Swift file that imports/references the queried file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImporterRow {
    /// The importing file, relative to the repo root.
    pub file: String,
    /// Traversal depth (1 = direct importer).
    pub depth: usize,
}

/// One SwiftPM or Xcode test target that transitively covers the queried file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestTargetRow {
    pub target: String,
    /// SwiftPM package directory or Xcode `.xcodeproj`/`.xcworkspace` path, relative to repo root.
    pub package: String,
    /// Command that runs this target (`swift test` for SwiftPM, `xcodebuild test` for Xcode,
    /// or the declared `tests.swift.baseCommands` argv).
    pub command: String,
}

/// Non-fatal diagnostic recorded while loading configured Swift/Xcode inputs.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct SwiftWarning {
    #[serde(rename = "type")]
    pub r#type: String,
    /// Relative path to the project, workspace, test plan, or scheme that could not be fully analyzed.
    pub file: String,
    pub message: String,
}

/// Structured result for `swift importers` and `swiftImporters()`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SwiftImportersReport {
    pub importers: Vec<ImporterRow>,
    pub warnings: Vec<SwiftWarning>,
}

/// Structured result for `swift test-targets` and `swiftTestTargets()`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SwiftTestTargetsReport {
    pub test_targets: Vec<TestTargetRow>,
    pub warnings: Vec<SwiftWarning>,
}

pub(super) fn collect_warnings(root: &Path, facts: &SwiftFactMap) -> Vec<SwiftWarning> {
    let mut warnings: Vec<SwiftWarning> = facts
        .xcode_diagnostics
        .iter()
        .map(|diag| SwiftWarning {
            r#type: "swift-xcode-incomplete".into(),
            file: crate::codebase::ts_source::relative_slash_path(root, &diag.path),
            message: format!("Incomplete Xcode project analysis. {}", diag.message),
        })
        .collect();
    warnings.sort();
    warnings.dedup();
    warnings
}
