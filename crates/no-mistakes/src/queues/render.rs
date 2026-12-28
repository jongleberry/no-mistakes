mod check_output;

use anyhow::Result;
pub(super) use check_output::print_check;
use no_mistakes::cli::{print_json, Format};
use no_mistakes::queue::{
    format_diagnostic, is_check_warning, Diagnostic, DiagnosticKind, Edge, PreparedProjectReport,
};
use std::collections::BTreeSet;

pub(super) fn print_edges(edges: &[Edge], format: Format) -> Result<()> {
    match format {
        Format::Json => print_json(edges),
        Format::Yml => println!("{}", serde_yaml::to_string(edges)?),
        Format::Md => {
            println!("# Queue edges");
            for edge in edges {
                println!("- `{}` -> `{}` ({})", edge.from, edge.to, edge.kind);
            }
        }
        Format::Paths => print_edge_paths(edges),
        Format::Human => {
            for edge in edges {
                println!("{} -> {}", edge.from, edge.to);
            }
        }
    }
    Ok(())
}

pub(super) fn print_related(roots: &[String], edges: &[Edge], format: Format) -> Result<()> {
    match format {
        Format::Json => print_json(edges),
        Format::Yml => println!("{}", serde_yaml::to_string(edges)?),
        Format::Md => {
            println!("# Related queue files");
            for edge in edges {
                println!("- `{}` -> `{}`", edge.from, edge.to);
            }
        }
        Format::Paths => print_edge_paths(edges),
        Format::Human => {
            println!("{}", roots.join(", "));
            for edge in edges {
                println!("  {} -> {}", edge.from, edge.to);
            }
        }
    }
    Ok(())
}

fn print_edge_paths(edges: &[Edge]) {
    let paths: BTreeSet<&str> = edges
        .iter()
        .flat_map(|e| [e.from.as_str(), e.to.as_str()])
        .collect();
    for p in paths {
        println!("{p}");
    }
}

pub(super) fn print_graph_warnings(report: &PreparedProjectReport) {
    for diagnostic in &report.report().diagnostics {
        if matches!(
            diagnostic.kind,
            DiagnosticKind::ProcessorWarning | DiagnosticKind::UnreadSource
        ) {
            no_mistakes::diagnostics::print_stderr(format_args!(
                "{}",
                format_diagnostic(diagnostic)
            ));
        }
    }
    for warning in report.unmatched_glob_warnings() {
        no_mistakes::diagnostics::print_stderr(format_args!("{warning}"));
    }
}

pub(super) fn print_diagnostics_stderr(diagnostics: &[Diagnostic], include_all: bool) {
    for diagnostic in diagnostics {
        if !include_all && !is_check_warning(diagnostic) {
            continue;
        }
        no_mistakes::diagnostics::print_stderr(format_args!("{}", format_diagnostic(diagnostic)));
    }
}
