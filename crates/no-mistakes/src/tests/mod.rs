use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::DepGraph;
use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

pub mod args;
pub mod audit;
pub mod changed_files;
pub mod comment;
pub mod config_invalidation;
pub mod configured_plan;
pub mod configured_plan_candidates;
pub mod diff_parser;
pub mod dotnet_dependency_changes;
pub mod git_diff;
pub mod graph;
pub mod impact;
mod impact_graph;
// Belongs to the testing family; files stay in src/impacted_checks/ so
// .ast-grep/rules/no-aggregate-standalone-analysis.yml (ignores **/tests/**) keeps covering them.
#[path = "../impacted_checks/mod.rs"]
pub mod impacted_checks;
pub mod lockfile_changes;
pub mod package_manifest_changes;
pub mod plan;
pub mod plan_output;
pub mod prepared_plan;
mod reverse_query_impact;
pub mod swift_manifest_changes;
pub mod swift_resolved_changes;
pub mod targets;
pub mod why;

mod plan_finish;
mod plan_incompleteness;
mod unresolved_config;
pub use plan_incompleteness::{PlanIncompleteness, PlanIncompletenessKind};

pub use args::TestsArgs;
pub use args::*;

mod plan_types;
pub use plan_types::*;

/// The stable identity of a plan warning. Resource diagnostics are line-aware,
/// so two dynamic calls in the same consumer must remain distinct.
pub type WarningKey = (String, String, Option<u32>);

pub fn warning_key(warning: &Warning) -> WarningKey {
    (warning.r#type.clone(), warning.file.clone(), warning.line)
}

/// Add the stable warning projection for graph edges whose targets may be
/// unresolved at analysis time.
pub fn push_edge_warning(
    root: &Path,
    curr: &no_mistakes::codebase::dependencies::graph::NodeId,
    parent: &no_mistakes::codebase::dependencies::graph::NodeId,
    kind: no_mistakes::codebase::dependencies::graph::EdgeKind,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) {
    use no_mistakes::codebase::dependencies::graph::EdgeKind;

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
                    "Dynamic HTTP call in `{}` to backend `{}`.",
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

pub fn run(args: TestsArgs) -> Result<ExitCode> {
    match args.command {
        TestsCommand::Plan(sub_args) => plan::run(*sub_args),
        TestsCommand::Targets(sub_args) => targets::run(sub_args),
        TestsCommand::Impact(sub_args) => impact::run(sub_args),
        TestsCommand::Why(sub_args) => why::run(sub_args),
        TestsCommand::Comment(sub_args) => comment::run(sub_args),
        TestsCommand::Graph(sub_args) => graph::run(sub_args),
        TestsCommand::Audit(sub_args) => audit::run(sub_args),
    }
}

const _: fn(TestsArgs) -> Result<ExitCode> = run;
pub(crate) use reverse_query_impact::run_reverse_query_test_impact;

pub(crate) use impact_graph::{
    build_test_impact_graph, build_test_impact_graph_for_reverse_query_with_prepared,
    ReverseQueryImpactRequest,
};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mod_serde_tests.rs"]
mod serde_tests;
