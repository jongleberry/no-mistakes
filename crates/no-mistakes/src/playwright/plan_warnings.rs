use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use crate::tests::{plan, ImpactEdgeDetail, Warning};
use std::collections::HashSet;
use std::path::Path;

#[path = "resource_warnings.rs"]
mod resource_warnings;
pub use resource_warnings::{
    group_dynamic_resource_warnings, push_resource_diagnostics,
    push_resource_diagnostics_for_framework,
};
/// The stable identity of a plan warning. Resource diagnostics are line-aware,
/// so two dynamic calls in the same consumer must remain distinct.
pub type WarningKey = (String, String, Option<u32>);

pub type WarningMessageKey = (String, String, Option<u32>, String);

pub fn warning_key(warning: &Warning) -> WarningKey {
    (warning.r#type.clone(), warning.file.clone(), warning.line)
}

pub fn warning_message_key(warning: &Warning) -> WarningMessageKey {
    (
        warning.r#type.clone(),
        warning.file.clone(),
        warning.line,
        warning.message.clone(),
    )
}

/// Append `extra` warnings in one O(N + M) pass without duplicating an
/// existing `(type, file, line, message)` entry, preserving per-dependency
/// warnings on the same manifest.
pub fn push_unique_warnings(warnings: &mut Vec<Warning>, extra: impl IntoIterator<Item = Warning>) {
    let mut iter = extra.into_iter().peekable();
    if iter.peek().is_none() {
        return;
    }
    let mut seen: HashSet<WarningMessageKey> = warnings.iter().map(warning_message_key).collect();
    for warning in iter {
        if seen.insert(warning_message_key(&warning)) {
            warnings.push(warning);
        }
    }
}

/// Build the standard warning for a changed package dependency with no causal
/// path to any configured test.
pub fn untraceable_package_dependency_warning(lockfile: &str, package_name: &str) -> Warning {
    Warning {
        r#type: "package-dependency-untraceable".to_string(),
        message: if crate::tests::lockfile_changes::native_framework(lockfile).is_some() {
            format!("`{lockfile}` changed `{package_name}` without a matching import path to a configured test. Run the affected suite or enable unaccountedChangedFilesFallback.")
        } else {
            format!(
            "`{lockfile}` changed `{package_name}` without a causal path to a configured test; full-suite selection requires global fallback opt-in",
        )
        },
        file: lockfile.to_string(),
        line: None,
    }
}

/// Add the stable warning projection for graph edges whose targets may be
/// unresolved at analysis time.
pub fn push_edge_warning(
    graph: &DepGraph,
    root: &Path,
    curr: &NodeId,
    parent: &NodeId,
    kind: EdgeKind,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) {
    let (warning_type, message, file) = match kind {
        EdgeKind::DynamicImport
            if curr.as_file().zip(parent.as_file()).is_some_and(|(file, target)| {
                graph.parse_error(file).is_none()
                    && graph.import_targets.get(file)
                        .is_some_and(|imports| imports.proves_dynamic_target(target))
            }) => return,
        EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport => (
            "dynamic-import",
            "Cannot prove every import() target and call path in this file. Use a literal module path for each import(), check that each file exists, and run tests for branches called only at runtime.".into(),
            plan::slash_node_name(curr, root),
        ),
        EdgeKind::HttpCall => {
            // An export-level caller (`file#export`) still warns on its file.
            let file = match curr {
                NodeId::Symbol { file, .. } => {
                    crate::codebase::ts_source::relative_slash_path(root, file)
                }
                _ => plan::slash_node_name(curr, root),
            };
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
        EdgeKind::ProcessSpawn | EdgeKind::UnreadableLaunch => {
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
