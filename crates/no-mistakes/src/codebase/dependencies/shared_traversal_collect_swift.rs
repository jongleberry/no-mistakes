/// Swift package reading gaps as traversal diagnostics. A manifest or Xcode
/// project the reader cannot fully read leaves the graph incomplete — every
/// dependents or dependencies answer over it can miss real links — so the
/// report says what could not be read, in the same shape `swift test-targets`
/// warns about. `collect_warnings` formats the same entries for the Swift
/// commands; keep both messages in sync.
fn swift_traversal_diagnostics(
    shared: &SharedTraversalContext,
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};
    let Some(facts) = shared
        .prepared_test_projects
        .as_ref()
        .and_then(|projects| projects.swift_facts())
    else {
        return Vec::new();
    };
    let xcode = facts.xcode_diagnostics.iter().map(|diag| TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::SwiftXcodeIncomplete,
        config: None,
        file: Some(diag.path.clone()),
        line: None,
        detail: format!("Incomplete Xcode project analysis. {}", diag.message),
        candidates: Vec::new(),
    });
    let gaps = facts
        .packages
        .iter()
        .flat_map(|package| &package.manifest_gaps);
    let manifests = gaps.map(|(manifest, gap)| TsConfigDiagnostic {
        kind: TsConfigDiagnosticKind::SwiftManifestIncomplete,
        config: None,
        file: Some(manifest.clone()),
        line: Some(gap.line),
        detail: format!("Incomplete Swift package manifest analysis. {}", gap.message),
        candidates: Vec::new(),
    });
    let mut diagnostics: Vec<_> = xcode.chain(manifests).collect();
    diagnostics.sort();
    diagnostics.dedup();
    diagnostics
}

/// Swift edges are in scope unless the traversal explicitly excludes every
/// Swift edge kind.
fn swift_edges_in_scope(allowed: Option<&std::collections::HashSet<graph::EdgeKind>>) -> bool {
    allowed.is_none_or(|kinds| {
        [
            graph::EdgeKind::SwiftImport,
            graph::EdgeKind::SwiftReference,
            graph::EdgeKind::SwiftPackageDependency,
        ]
        .iter()
        .any(|kind| kinds.contains(kind))
    })
}
