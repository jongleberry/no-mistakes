use super::render::{render, resolve_format, to_json, Report};
use super::reverse::{build_reverse_analysis, build_reverse_index_from_prepared};
use super::shared::{rel_str, resolve_target_with_config, ReversePrepared, Target};
use crate::cli::Format;
use crate::codebase::testing_analysis::{self, ReverseQueryTestImpactInput};
use anyhow::Result;
use is_terminal::IsTerminal;
use serde::Serialize;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// `importers`: the files that directly import a file, with a dependents count.
/// `--tests` adds the transitive impacted-test set (builds the dependency graph).
#[derive(clap::Parser, Debug)]
pub struct ImportersArgs {
    /// The TS/JS file whose importers to find (relative to --root or absolute).
    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    /// Also compute the transitive set of tests impacted by this file.
    #[arg(long, default_value_t = false)]
    pub tests: bool,

    /// Project root (default: current working directory).
    #[arg(long, value_name = "PATH")]
    pub root: Option<PathBuf>,

    /// Path to tsconfig.json for resolving import specifiers.
    #[arg(long, value_name = "FILE")]
    pub tsconfig: Option<PathBuf>,

    /// Output format: json, yml, md, paths, human.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<Format>,

    /// Shorthand for `--format json`.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TestImpact {
    tests: Vec<String>,
    count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportersReport {
    file: String,
    direct_importers: Vec<String>,
    dependents_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    test_impact: Option<TestImpact>,
    #[serde(flatten)]
    diagnostics: super::diagnostics::QueryDiagnostics,
}

fn test_impact(
    args: &ImportersArgs,
    target: &Target,
    ordinary_reverse: &mut ReversePrepared,
) -> Result<(
    TestImpact,
    crate::codebase::dependencies::graph::SymbolIndex,
    super::diagnostics::QueryDiagnostics,
)> {
    let config = target.config(target.explicit_config.as_deref())?;
    let (tests, mut facts) =
        (testing_analysis::hooks().reverse_query_test_impact)(ReverseQueryTestImpactInput {
            root: &target.root,
            abs_file: &target.abs_file,
            tsconfig_path: args.tsconfig.as_deref(),
            config: config.as_ref(),
            visible: &target.visible_paths,
            sources: &target.sources,
            session: &target.session,
            ordinary_graph_files: &ordinary_reverse.graph_files,
        })?;
    // The impact planner consumes its graph. Build the ordinary projection
    // afterwards so the large graph and SymbolIndex are not live together.
    // Reuse parsed facts, but admit paths independently with the ordinary catalog.
    let plan = crate::codebase::ts_source::facts::TsFactPlan::imports_and_symbols();
    let admission = ordinary_reverse.admit_skipped_imports(target, &facts, plan)?;
    if let Some(admitted) = admission.admitted {
        facts.extend(admitted);
    }
    let ordinary_index = build_reverse_index_from_prepared(target, ordinary_reverse, &facts);
    let files = ordinary_reverse.graph_files.indexable();
    let mut diagnostics =
        super::diagnostics::QueryDiagnostics::from_prepared(files, &facts, &target.root);
    diagnostics.record_versioned_readers(ordinary_reverse, target);
    let globs = ordinary_reverse.glob_inputs(target);
    diagnostics.record_computed_loads(&globs, &facts, &target.abs_file);
    diagnostics.record_jsdoc_gaps(&ordinary_index, &target.abs_file, &target.root);
    diagnostics.record_build_output_imports_skipped(admission.omitted_build_output_imports);
    Ok((
        TestImpact {
            count: tests.len(),
            tests,
        },
        ordinary_index,
        diagnostics,
    ))
}

fn compute_with_config(
    args: &ImportersArgs,
    config: Option<&std::path::Path>,
) -> Result<ImportersReport> {
    let target = resolve_target_with_config(
        &args.file,
        args.root.as_deref(),
        args.tsconfig.as_deref(),
        config,
    )?;
    let (direct_importers, test_impact, diagnostics) = if args.tests {
        // Test impact adds runner/project resolver scopes. Collect a single
        // union fact map, then project it through the ordinary reverse catalog
        // so pre-existing importer fields keep their original semantics.
        let mut ordinary_reverse = target.prepare_reverse()?;
        let (impact, index, diagnostics) = test_impact(args, &target, &mut ordinary_reverse)?;
        let importers: Vec<String> = index
            .file_importers(&target.abs_file)
            .iter()
            .map(|importer| rel_str(importer, &target.root))
            .collect();
        (importers, Some(impact), diagnostics)
    } else {
        let analysis = build_reverse_analysis(&target)?;
        let importers: Vec<String> = analysis
            .index
            .file_importers(&target.abs_file)
            .iter()
            .map(|importer| rel_str(importer, &target.root))
            .collect();
        (importers, None, analysis.diagnostics)
    };

    Ok(ImportersReport {
        file: rel_str(&target.abs_file, &target.root),
        dependents_count: direct_importers.len(),
        direct_importers,
        test_impact,
        diagnostics,
    })
}

impl Report for ImportersReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        writeln!(w, "{} ({} dependents)", self.file, self.dependents_count)?;
        self.diagnostics.write_human(w)?;
        for importer in &self.direct_importers {
            writeln!(w, "  {importer}")?;
        }
        if let Some(impact) = &self.test_impact {
            writeln!(w, "impacts {} tests:", impact.count)?;
            for test in &impact.tests {
                writeln!(w, "  {test}")?;
            }
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        self.diagnostics.warn_versioned_readers();
        for importer in &self.direct_importers {
            writeln!(w, "{importer}")?;
        }
        Ok(())
    }
}

pub fn run(args: ImportersArgs) -> Result<ExitCode> {
    let report = compute_with_config(&args, None)?;
    report.diagnostics.warn_source_skips();
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let stdout = io::stdout();
    let mut out = stdout.lock();
    render(&report, format, &mut out)?;
    Ok(ExitCode::SUCCESS)
}

pub fn run_json(args: ImportersArgs) -> Result<String> {
    run_json_with_config(args, None)
}

pub fn run_json_with_config(
    args: ImportersArgs,
    config: Option<&std::path::Path>,
) -> Result<String> {
    to_json(&compute_with_config(&args, config)?)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
