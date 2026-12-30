use crate::tests::plan::{
    bfs_path_find, path_confidence, relative_path, resource_edge_detail, slash_node_name,
    symbol_aware_start_nodes,
};
use crate::tests::{
    push_resource_diagnostics, warning_key, Confidence, ImpactArgs, ImpactReason, PlanFormat,
    SelectedTest, TestPlan, Warning, WarningKey,
};
use anyhow::{Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes::codebase::dependencies::parse_entrypoint;
use no_mistakes::config::v2::NoMistakesConfig;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod finish;
mod generate;
mod launch_links;
mod registry;
pub(crate) use generate::generate_impact_plan_with_prepared;
use registry::{compile_registry_globset, push_registry_hints};

pub fn run(args: ImpactArgs) -> Result<ExitCode> {
    let plan = generate_impact_plan(&args)?;

    let format = if args.json {
        PlanFormat::Json
    } else {
        args.format
            .map(PlanFormat::from)
            .unwrap_or(PlanFormat::Json)
    };
    let output = super::plan_output::prepare(&plan, format, "tests impact", Default::default());
    crate::invocation::commit_timeout()?;
    // Before a failed render: the warning can name the tests that made it fail.
    if matches!(format, PlanFormat::Commands | PlanFormat::Paths) {
        crate::tests::stderr_warnings::print(&plan.warnings);
    }
    output?.write(std::io::BufWriter::new(std::io::stdout().lock()))?;

    Ok(ExitCode::SUCCESS)
}

const _: fn(ImpactArgs) -> Result<ExitCode> = run;

pub(super) fn script_parse_error_warnings(root: &Path, graph: &DepGraph) -> Vec<super::Warning> {
    let mut warnings: Vec<_> = graph
        .script_parse_errors()
        .into_iter()
        .map(|(path, error)| super::Warning {
            r#type: "source-parse-error".into(),
            file: no_mistakes_invocation::RepoPath::slash_os_display(
                path.strip_prefix(root).unwrap_or(path),
            ),
            line: None,
            message: format!("{error}. Test selection may be incomplete."),
        })
        .collect();
    for (path, gap) in graph.component_resource_gaps() {
        warnings.push(super::Warning {
            r#type: "source-parse-error".into(),
            file: no_mistakes_invocation::RepoPath::slash_os_display(
                path.strip_prefix(root).unwrap_or(path),
            ),
            line: None,
            message: format!("{gap}. Test selection may be incomplete."),
        });
    }
    warnings
}

pub(crate) fn script_graph_warnings(root: &Path, graph: &DepGraph) -> Vec<super::Warning> {
    let mut warnings = script_parse_error_warnings(root, graph);
    for gap in graph.version_gaps() {
        warnings.push(super::Warning {
            r#type: "unknown-types-version".into(),
            file: no_mistakes_invocation::RepoPath::slash_os_display(
                gap.reader.strip_prefix(root).unwrap_or(&gap.reader),
            ),
            line: None,
            message: format!("The compiler version is unknown. The plan includes possible targets from typesVersions or types@ conditions of '{}'.", gap.specifier),
        });
    }
    warnings
}

pub fn generate_impact_plan(args: &ImpactArgs) -> Result<TestPlan> {
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let root = no_mistakes::cli::resolve_optional_root(Some(&args.root), &cwd);
    let root = no_mistakes::codebase::ts_resolver::normalize_path(&root);
    let root = root.canonicalize().unwrap_or(root);

    let (config, impact_graph) = crate::tests::build_test_impact_graph(
        root.as_path(),
        args.tsconfig.as_deref(),
        args.config.as_deref(),
        args.include_symbols,
    )?;
    generate_impact_plan_with_prepared(args, &root, &config, impact_graph)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "impact_registry_edge_tests.rs"]
mod registry_edge_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "impact_tests.rs"]
mod tests;
