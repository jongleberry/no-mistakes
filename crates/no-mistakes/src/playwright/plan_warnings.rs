use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use crate::tests::{plan, ImpactEdgeDetail, Warning};
use std::collections::HashSet;
use std::path::Path;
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

/// Except for unreadable pages, surface only calls in a changed file or an
/// already-selected graph path. Unresolved calls deliberately have no graph edge,
/// so they are warnings rather than a fallback signal.
pub fn push_resource_diagnostics(
    graph: &DepGraph,
    root: &Path,
    file: &Path,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    if graph.resource_diagnostics().is_empty() {
        return;
    }
    let normalized = no_mistakes::codebase::ts_resolver::normalize_path(file);
    use no_mistakes::codebase::ts_resources::ResourceDiagnosticKind;
    for diagnostic in graph.plan_resource_diagnostics(&normalized) {
        let relative =
            no_mistakes::codebase::ts_source::relative_slash_path(root, &diagnostic.consumer);
        let line = u32::try_from(diagnostic.line).unwrap_or(u32::MAX);
        let (kind, what, problem, fix) = match diagnostic.kind {
            ResourceDiagnosticKind::DynamicPath => (
                "dynamic-resource-path",
                "Dynamic filesystem resource path",
                "resolved statically",
                "use a literal path",
            ),
            ResourceDiagnosticKind::DynamicPattern => (
                "dynamic-resource-pattern",
                "Dynamic filesystem resource pattern",
                "resolved statically",
                "use a literal glob pattern",
            ),
            ResourceDiagnosticKind::DynamicCwd => (
                "dynamic-resource-cwd",
                "Dynamic filesystem resource cwd",
                "resolved statically",
                "use a literal cwd",
            ),
            ResourceDiagnosticKind::UnreadableHtmlBundle => (
                "unreadable-html-bundle",
                "Bundled HTML page referenced",
                "read, so its module scripts are unknown",
                "make the page readable",
            ),
            ResourceDiagnosticKind::UnsupportedPattern => (
                "unsupported-resource-pattern",
                "Filesystem glob pattern",
                "parsed, so the files it reads are unknown",
                "correct its brackets, braces and ranges, write a literal `[` as `[[]`,",
            ),
        };
        let location = match diagnostic.kind {
            ResourceDiagnosticKind::DynamicPath => String::new(),
            _ => format!(" in `{relative}` at line {line}"),
        };
        let warning = Warning {
            r#type: kind.to_string(),
            message: format!(
                "{what}{location} cannot be {problem}; {fix} or configure a test target trigger."
            ),
            file: relative,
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
