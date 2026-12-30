mod enum_glob;
mod import_prefixes;
mod parse;
mod parse_attrs;
mod parse_bindings;
mod parse_cfg;
mod parse_generics;
mod parse_items;
mod parse_refs;
mod parse_refs_helpers;
mod parse_refs_scope;
mod resolve;
mod resolve_exports;
mod resolve_exports_scc;
mod resolve_index;
mod resolve_index_decls;
mod resolve_modules;
mod resolve_paths;
mod resolve_reexports;
mod resolve_report;
mod resolve_scope;
mod resolve_scope_lookup;
mod resolve_scope_pat;
mod resolve_scope_pat_value;
mod resolve_vis;

use super::{append_native_report, native_uncertain, NativeContext};
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::ordinary_workspace;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn check(ctx: &NativeContext<'_>) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let manifest_dirs: Vec<PathBuf> = ctx
        .files
        .iter()
        .filter(|path| path.file_name().and_then(|n| n.to_str()) == Some("Cargo.toml"))
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    let workspace = ordinary_workspace(ctx.root, ctx.files, &manifest_dirs, &[], ctx.sources);
    for manifest in &workspace.failed_manifests {
        diagnostics.unanalyzable(
            ctx.policy,
            native_uncertain(
                ctx,
                manifest,
                1,
                "failed to read or parse Cargo.toml manifest for Rust crate analysis",
            ),
        );
    }
    let mut rs_files: Vec<PathBuf> = ctx
        .files
        .iter()
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("rs"))
        .filter(|path| !workspace.is_excluded_file(path))
        .cloned()
        .collect();
    rs_files.sort();
    rs_files.dedup();

    let mut owned_files = Vec::new();
    for file in &rs_files {
        if workspace.owner_dir(file).is_some() {
            owned_files.push(file.clone());
        } else if ctx.options.test(file)
            || (ctx.options.production(file) && ctx.filter.is_match(file))
        {
            diagnostics.unanalyzable(
                ctx.policy,
                native_uncertain(
                    ctx,
                    file,
                    1,
                    "missing Cargo.toml manifest; cannot establish Rust crate boundary",
                ),
            );
        }
    }
    if owned_files.is_empty() {
        return Ok(diagnostics);
    }

    let parsed: Vec<_> = owned_files
        .par_iter()
        .map(|path| (path.clone(), parse::parse_file(path, ctx.sources)))
        .collect();

    let mut parsed_files = BTreeMap::new();
    let mut broken_crates = BTreeSet::new();
    for (path, result) in parsed {
        match result {
            Ok(file) => {
                for (line, reason) in &file.unanalyzable {
                    diagnostics
                        .unanalyzable(ctx.policy, native_uncertain(ctx, &path, *line, reason));
                    if !ctx.options.test(&path) {
                        if let Some(owner) = workspace.owner_dir(&path) {
                            broken_crates.insert(owner.to_path_buf());
                        }
                    }
                }
                parsed_files.insert(path, file);
            }
            Err((line, reason)) => {
                diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, &path, line, &reason));
                if !ctx.options.test(&path) {
                    if let Some(owner) = workspace.owner_dir(&path) {
                        broken_crates.insert(owner.to_path_buf());
                    }
                }
            }
        }
    }

    let report = resolve::analyze(ctx, &workspace, &parsed_files, &broken_crates);
    append_native_report(ctx, &mut diagnostics, report.unanalyzable, report.findings);
    Ok(diagnostics)
}
