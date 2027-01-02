use super::render::{render, resolve_format, to_json};
use super::reverse::{direct_importer_paths, export_importer_paths, find_export_index};
use super::shared::{rel_str, resolve_target_with_config};
use crate::codebase::ts_symbols::Export;
use anyhow::{Context, Result};
use is_terminal::IsTerminal;
use std::{io, path::Path, process::ExitCode};

mod angular;
mod args;
mod extensions;
mod framework;
mod language;
mod next;
mod render;
mod router;
mod storybook;
mod tanstack;
mod vite;
pub use args::DeadExportsArgs;
pub use language::language_report_with_prepared;
pub use render::DeadExportsReport;
use render::DeadResult;
pub(crate) use storybook::StorybookCollector;

fn compute_with_config(args: &DeadExportsArgs, config: Option<&Path>) -> Result<DeadExportsReport> {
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
    super::ensure_module_target(&target, "dead-exports")?;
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
    let (mut analysis, vitest, storybook_collector) = framework::analyze(&target, &v2_config)?;
    let angular = angular::inspect(&target);
    angular::apply_malformed(&angular, &mut analysis.diagnostics, &target.root);
    let router = router::select(&target, &analysis);
    let tanstack = tanstack::TanstackContext::analyze(&target, &source);
    let symbols = analysis.symbols(&target)?;
    let storybook = storybook::StorybookContext::analyze(
        &target,
        storybook_collector.as_deref(),
        &analysis.facts,
        &symbols,
        &source,
    );
    let mut diagnostics = analysis.diagnostics;
    if let Some(ctx) = &storybook {
        ctx.apply_gaps(&mut diagnostics, &target.root);
    }
    // Each entry pairs the display name with the matching export (when one
    // exists), so default and `export *` rows are looked up correctly even when
    // names are passed explicitly.
    let cjs_start = symbols
        .exports
        .len()
        .saturating_sub(symbols.commonjs_exports);
    let entries: Vec<(String, Option<&Export>, bool)> = if args.names.is_empty() {
        symbols
            .exports
            .iter()
            .enumerate()
            .filter(|(index, _)| !symbols.is_split_type(*index))
            .map(|(index, export)| (export.name.clone(), Some(export), index >= cjs_start))
            .collect()
    } else {
        args.names
            .iter()
            .map(|name| {
                let index = find_export_index(&symbols, name);
                (
                    name.clone(),
                    index.map(|index| &symbols.exports[index]),
                    index.is_some_and(|index| index >= cjs_start),
                )
            })
            .collect()
    };
    let tool_contract = std::sync::OnceLock::new();
    let extension = extensions::classify(&target, &analysis.catalog, &entries);
    let mut results: Vec<DeadResult> = entries
        .iter()
        .map(|(name, export, commonjs)| {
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
            let angular_reason =
                angular::row_reason(via_rep, &angular, &target, *export, &v2_config);
            let reason = angular_reason.or_else(|| {
                framework::contract(
                    &target,
                    (*export)?,
                    &v2_config,
                    vitest == framework::Selection::Active,
                    *commonjs,
                    &tool_contract,
                )
            });
            let (reason, tanstack_uncertain) = match reason {
                Some(reason) => (Some(reason), false),
                None => match (*export, &tanstack) {
                    (Some(export), Some(ctx)) => ctx.evaluate(&target, export, &mut diagnostics),
                    _ => (None, false),
                },
            };
            let (reason, storybook_uncertain) = match (reason, *export, &storybook) {
                (None, Some(export), Some(ctx)) => ctx.evaluate(export),
                (reason, _, _) => (reason, false),
            };
            let reason = reason.or_else(|| router.as_ref()?.reason((*export)?));
            let uncertain = importers.is_empty()
                && (reason == Some("react-router-unknown")
                    || export.is_none()
                    || tanstack_uncertain
                    || storybook_uncertain
                    || (vitest == framework::Selection::Unknown
                        && export.is_some_and(next::is_default_value)));
            let mut row = DeadResult {
                reason,
                additional_reasons: Vec::new(),
                name: name.clone(),
                referenced: !importers.is_empty(),
                importer_count: importers.len(),
                uncertain,
                generated,
            };
            extension.apply(*export, &mut row);
            Ok(row)
        })
        .collect::<Result<_>>()?;

    if diagnostics.has_unknown_reader() || !angular.malformed_manifests.is_empty() {
        for row in &mut results {
            row.uncertain |= row.dead();
        }
    }
    let any_dead = results.iter().any(DeadResult::dead);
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

pub fn run_json_with_config(args: DeadExportsArgs, config: Option<&Path>) -> Result<String> {
    to_json(&compute_with_config(&args, config)?)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod router_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
