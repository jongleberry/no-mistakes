use crate::codebase::swift::{is_swift_manifest_file, SwiftFactMap};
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
    /// Relative path to the package folder, manifest, project, workspace, test plan, or scheme that could
    /// not be fully analyzed.
    pub file: String,
    /// Line of a package manifest whose targets, dependencies or local packages could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub message: String,
}

impl SwiftWarning {
    /// `file` or `file:line`, for text output.
    pub fn location(&self) -> String {
        let line = self.line.map(|line| format!(":{line}"));
        format!("{}{}", self.file, line.unwrap_or_default())
    }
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

pub(crate) fn collect_warnings(root: &Path, facts: &SwiftFactMap) -> Vec<SwiftWarning> {
    let relative = |path| crate::codebase::ts_source::relative_slash_path(root, path);
    let xcode = facts.xcode_diagnostics.iter().map(|diag| SwiftWarning {
        r#type: "swift-xcode-incomplete".into(),
        file: relative(&diag.path),
        line: None,
        message: format!("Incomplete Xcode project analysis. {}", diag.message),
    });
    let gaps = facts.packages.iter().flat_map(|pkg| &pkg.manifest_gaps);
    let manifests = gaps.map(|(manifest, gap)| SwiftWarning {
        r#type: "swift-manifest-incomplete".into(),
        file: relative(manifest),
        line: Some(gap.line),
        message: format!(
            "Incomplete Swift package manifest analysis. {}",
            gap.message
        ),
    });
    let unread = facts.unread_files.iter();
    let unread = unread.filter(|path| is_swift_manifest_file(path));
    let unread = unread.map(|manifest| SwiftWarning {
        r#type: "swift-manifest-incomplete".into(),
        file: relative(manifest),
        line: None,
        message: "Incomplete Swift package manifest analysis. The file cannot be read, so its \
                  package is left out. Make it a readable UTF-8 file."
            .into(),
    });
    let missing = facts.missing_package_roots.iter().map(|path| SwiftWarning {
        r#type: "swift-manifest-incomplete".into(),
        file: if path == root { ".".into() } else { relative(path) },
        line: None,
        message: "No usable Swift manifest was found in this folder, so its package is left out. \
                  Check tests.swift.packages and tests.swift.toolchainVersion, or add Package.swift."
            .into(),
    });
    let mut warnings: Vec<SwiftWarning> = xcode
        .chain(manifests)
        .chain(unread)
        .chain(missing)
        .collect();
    warnings.sort();
    warnings.dedup();
    warnings
}
