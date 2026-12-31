use super::render::{render, resolve_format, to_json};
use super::reverse::{direct_importer_paths, export_importer_paths, find_export};
use super::shared::{rel_str, resolve_target_with_config};
use crate::codebase::ts_symbols::Export;
use anyhow::{Context, Result};
use is_terminal::IsTerminal;
use serde::Serialize;
use std::io;
use std::process::ExitCode;

mod angular;
mod args;
mod framework;
mod language;
mod next;
mod render;
mod vite;
pub use args::DeadExportsArgs;
pub use language::language_report_with_prepared;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeadResult {
    name: String,
    referenced: bool,
    importer_count: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    uncertain: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    generated: bool,
}

impl DeadResult {
    /// An uncertain export is reported, but it is not a finding.
    fn dead(&self) -> bool {
        !self.referenced && !self.uncertain && self.reason.is_none()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeadExportsReport {
    file: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    generated: bool,
    results: Vec<DeadResult>,
    any_dead: bool,
    #[serde(flatten)]
    diagnostics: super::diagnostics::QueryDiagnostics,
}

fn compute_with_config(
    args: &DeadExportsArgs,
    config: Option<&std::path::Path>,
) -> Result<DeadExportsReport> {
    if let Some(rows) =
        super::lang_refs::language_dead_rows(&args.file, &args.names, args.root.as_deref(), config)?
    {
        return Ok(language::language_dead_report(rows));
    }
    let target = resolve_target_with_config(
        &args.file,
        args.root.as_deref(),
        args.tsconfig.as_deref(),
        config,
    )?;
    // Embedded scripts provide graph edges, but the standalone export parser
    // cannot interpret component markup or compiler-generated exports.
    if target
        .abs_file
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("vue") || ext.eq_ignore_ascii_case("svelte"))
    {
        let file = rel_str(&target.abs_file, &target.root);
        anyhow::bail!(
            "{file}: dead-exports does not support Vue or Svelte components. Use dependents to find importers."
        );
    }
    let v2_config = target.config(target.explicit_config.as_deref())?;
    let source = target
        .sources
        .read_source_path(&target.abs_file)
        .with_context(|| format!("reading {}", target.abs_file.display()))?;
    let generated = crate::codebase::generated_sources::is_generated_file(
        &target.root,
        &target.abs_file,
        Some(&source),
        &v2_config.generated_sources,
    );
    let (mut analysis, vitest) = framework::analyze(&target, &v2_config)?;
    let angular = angular::inspect(&target);
    angular::apply_malformed(&angular, &mut analysis.diagnostics, &target.root);
    let symbols = analysis.symbols(&target)?;
    // Each entry pairs the display name with the matching export (when one
    // exists), so default and `export *` rows are looked up correctly even when
    // names are passed explicitly.
    let entries: Vec<(String, Option<&Export>)> = if args.names.is_empty() {
        symbols
            .listed_exports()
            .map(|export| (export.name.clone(), Some(export)))
            .collect()
    } else {
        args.names
            .iter()
            .map(|name| (name.clone(), find_export(&symbols, name)))
            .collect()
    };
    let mut results: Vec<DeadResult> = entries
        .iter()
        .map(|(name, export)| {
            let direct = match export {
                Some(e) => {
                    export_importer_paths(&analysis.index, &target.abs_file, e, &target.root)
                }
                None => {
                    direct_importer_paths(&analysis.index, &target.abs_file, name, &target.root)
                }
            };
            let (importers, via_rep) = angular::replacement_importers(
                &angular,
                &analysis.index,
                *export,
                name,
                &target.root,
                direct,
            );
            // A removed export can still have explicit importers. A wildcard
            // importer alone cannot establish that a requested name existed.
            if export.is_none()
                && importers.is_empty()
                && !crate::codebase::dependencies::may_export(&symbols, &target.abs_file, name)
            {
                anyhow::bail!(
                    "{} exports no `{name}`",
                    rel_str(&target.abs_file, &target.root)
                );
            }
            let reason =
                angular::row_reason(via_rep, &angular, &target, *export, &v2_config, &vitest);
            let uncertain = importers.is_empty()
                && (export.is_none()
                    || (vitest == framework::Selection::Unknown
                        && export.is_some_and(next::is_default_value)));
            Ok(DeadResult {
                reason,
                name: name.clone(),
                referenced: !importers.is_empty(),
                importer_count: importers.len(),
                uncertain,
                generated,
            })
        })
        .collect::<Result<_>>()?;

    if analysis.diagnostics.has_versioned_reader() || !angular.malformed_manifests.is_empty() {
        for row in &mut results {
            row.uncertain |= row.dead();
        }
    }
    let any_dead = results.iter().any(DeadResult::dead);
    let mut diagnostics = analysis.diagnostics;
    for warning in target.sources.auto_import_warnings() {
        diagnostics.record_gap(
            &no_mistakes_invocation::RepoPath::resolve_os_path(&target.root, &warning.file),
            &target.root,
            super::diagnostics::Reason::AutoImportDeclaration,
            warning.message.clone(),
        );
    }
    if symbols.incomplete_cjs_exports {
        diagnostics.record_incomplete_cjs_exports(&target.abs_file, &target.root);
    }
    Ok(DeadExportsReport {
        file: rel_str(&target.abs_file, &target.root),
        generated,
        results,
        any_dead,
        diagnostics,
    })
}

pub fn run(args: DeadExportsArgs) -> Result<ExitCode> {
    let report = compute_with_config(&args, None)?;
    report.diagnostics.warn_source_skips();
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let stdout = io::stdout();
    let mut out = stdout.lock();
    render(&report, format, &mut out)?;
    Ok(report.exit_code())
}

pub fn run_json(args: DeadExportsArgs) -> Result<String> {
    run_json_with_config(args, None)
}

pub fn run_json_with_config(
    args: DeadExportsArgs,
    config: Option<&std::path::Path>,
) -> Result<String> {
    to_json(&compute_with_config(&args, config)?)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
