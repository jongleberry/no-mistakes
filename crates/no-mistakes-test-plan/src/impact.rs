use anyhow::{Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes_core::codebase::dependencies::parse_entrypoint;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::tests::plan::{
    bfs_path_find, path_confidence, relative_path, resource_edge_detail, slash_node_name,
    symbol_aware_start_nodes,
};
use no_mistakes_core::tests::{
    push_resource_diagnostics, warning_key, Confidence, ImpactArgs, ImpactReason, PlanFormat,
    SelectedTest, TestPlan, Warning, WarningKey,
};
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
    let output = no_mistakes_core::tests::plan_output::prepare(
        &plan,
        format,
        "tests impact",
        Default::default(),
    );
    no_mistakes_core::invocation::commit_timeout()?;
    // Before a failed render: the warning can name the tests that made it fail.
    if matches!(format, PlanFormat::Commands | PlanFormat::Paths) {
        no_mistakes_core::tests::stderr_warnings::print(&plan.warnings);
    }
    output?.write(std::io::BufWriter::new(std::io::stdout().lock()))?;

    Ok(ExitCode::SUCCESS)
}

const _: fn(ImpactArgs) -> Result<ExitCode> = run;

pub use no_mistakes_core::tests::prepared_plan::script_graph_warnings;

pub fn generate_impact_plan(args: &ImpactArgs) -> Result<TestPlan> {
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let root = no_mistakes_core::cli::resolve_optional_root(Some(&args.root), &cwd);
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
    let root = root.canonicalize().unwrap_or(root);

    let (config, impact_graph) = no_mistakes_core::tests::build_test_impact_graph(
        root.as_path(),
        args.tsconfig.as_deref(),
        args.config.as_deref(),
        args.include_symbols,
    )?;
    generate_impact_plan_with_prepared(args, &root, &config, impact_graph)
}

#[cfg(test)]
#[path = "impact_registry_edge_tests.rs"]
mod registry_edge_tests;

#[cfg(test)]
mod tests;
