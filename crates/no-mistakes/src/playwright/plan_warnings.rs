use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use crate::tests::{plan, ImpactEdgeDetail, Warning};
use std::collections::HashSet;
use std::path::Path;
/// The stable identity of a plan warning. Resource diagnostics are line-aware,
/// so two dynamic calls in the same consumer must remain distinct.
pub type WarningKey = (String, String, Option<u32>);

pub fn warning_key(warning: &Warning) -> WarningKey {
    (warning.r#type.clone(), warning.file.clone(), warning.line)
}

/// Append a warning unless an identical `(type, file, line, message)` entry is
/// already present, preserving per-dependency warnings on the same manifest.
pub fn push_unique_warning(warnings: &mut Vec<Warning>, warning: Warning) {
    let key = warning_key(&warning);
    if !warnings
        .iter()
        .any(|existing| warning_key(existing) == key && existing.message == warning.message)
    {
        warnings.push(warning);
    }
}

/// Build the standard warning for a changed package dependency with no causal
/// path to any configured test.
pub fn untraceable_package_dependency_warning(lockfile: &str, package_name: &str) -> Warning {
    Warning {
        r#type: "package-dependency-untraceable".to_string(),
        message: format!(
            "`{lockfile}` changed `{package_name}` without a causal path to a configured test; full-suite selection requires global fallback opt-in",
        ),
        file: lockfile.to_string(),
        line: None,
    }
}

/// Add the stable warning projection for graph edges whose targets may be
/// unresolved at analysis time.
pub fn push_edge_warning(
    root: &Path,
    curr: &NodeId,
    parent: &NodeId,
    kind: EdgeKind,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) {
    let (warning_type, message, file) = match kind {
        EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport => {
            let file = plan::slash_node_name(curr, root);
            (
                "dynamic-import",
                format!("Dynamic import in `{}` might not be fully resolved.", file),
                file,
            )
        }
        EdgeKind::HttpCall => {
            let file = plan::slash_node_name(curr, root);
            (
                "http-call",
                format!(
                    "HTTP call in `{}` to backend `{}`.",
                    file,
                    plan::slash_node_name(parent, root)
                ),
                file,
            )
        }
        EdgeKind::ProcessSpawn => {
            let file = plan::slash_node_name(curr, root);
            (
                "process-spawn",
                format!("Process spawned in `{}`.", file),
                file,
            )
        }
        _ => return,
    };
    let warning = Warning {
        r#type: warning_type.to_string(),
        message,
        file,
        line: None,
    };
    if warnings_seen.insert(warning_key(&warning)) {
        warnings.push(warning);
    }
}

/// Surface only resource diagnostics that belong to a changed file or an
/// already-selected graph path. Dynamic calls deliberately have no graph edge,
/// so they are warnings rather than a fallback signal.
pub fn push_resource_diagnostics(
    graph: &DepGraph,
    root: &Path,
    file: &Path,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    let normalized = no_mistakes::codebase::ts_resolver::normalize_path(file);
    let relative = no_mistakes::codebase::ts_source::relative_slash_path(root, &normalized);
    for diagnostic in graph
        .resource_diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.consumer == normalized)
    {
        let line = u32::try_from(diagnostic.line).unwrap_or(u32::MAX);
        let (kind, what, fix) = match diagnostic.kind {
            no_mistakes::codebase::ts_resources::ResourceDiagnosticKind::DynamicPath => {
                ("dynamic-resource-path", "path", "use a literal path")
            }
            no_mistakes::codebase::ts_resources::ResourceDiagnosticKind::DynamicPattern => (
                "dynamic-resource-pattern",
                "pattern",
                "use a literal glob pattern",
            ),
            no_mistakes::codebase::ts_resources::ResourceDiagnosticKind::DynamicCwd => {
                ("dynamic-resource-cwd", "cwd", "use a literal cwd")
            }
        };
        let warning = Warning {
            r#type: kind.to_string(),
            message: format!(
                "Dynamic filesystem resource {what} in `{relative}` at line {line} cannot be resolved statically; {fix} or configure a test target trigger."
            ),
            file: relative.clone(),
            line: Some(line),
        };
        if seen.insert(warning_key(&warning)) {
            warnings.push(warning);
        }
    }
}

/// Keep optional edge provenance aligned with the public `via` path.  Omit
/// the field completely for ordinary paths so saved plan JSON remains stable.
pub fn via_details_from_edges(
    edges: &[no_mistakes::codebase::dependencies::graph::EdgeKind],
) -> Vec<Option<ImpactEdgeDetail>> {
    edges
        .iter()
        .map(|edge| match edge {
            no_mistakes::codebase::dependencies::graph::EdgeKind::VitestSetup(field) => {
                Some(ImpactEdgeDetail::VitestSetup {
                    field: field.as_str().to_string(),
                })
            }
            _ => None,
        })
        .collect()
}
