mod parse;
mod parse_helpers;
mod resolve;
mod resolve_build;
mod resolve_lookup;

use super::{append_native_report, native_uncertain, NativeContext};
use crate::codebase::swift::{collect_swift_facts_with_toolchain, is_swift_manifest_file};
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn check(ctx: &NativeContext<'_>) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let packages = discover_packages(ctx);
    let facts = collect_swift_facts_with_toolchain(
        ctx.root,
        ctx.files,
        &packages,
        ctx.config.tests.swift.toolchain_version.as_deref(),
        Some(ctx.sources),
    );

    let mut broken_targets = BTreeSet::new();
    for unread in &facts.unread_files {
        diagnostics.unanalyzable(
            ctx.policy,
            native_uncertain(ctx, unread, 1, "failed to read Swift source file"),
        );
    }

    let mut owned_swift: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    for file in ctx.files {
        if file.extension().and_then(|e| e.to_str()) != Some("swift")
            || is_swift_manifest_file(file)
        {
            continue;
        }
        let target = facts.files.get(file).and_then(|f| f.target.clone());
        let pkg_root = facts
            .packages
            .iter()
            .find(|pkg| file.starts_with(&pkg.package_root))
            .map(|pkg| pkg.package_root.clone());
        match (pkg_root, target) {
            (Some(pkg_root), Some(target)) => owned_swift.push((file.clone(), pkg_root, target)),
            _ if ctx.options.production(file) && ctx.filter.is_match(file) => {
                diagnostics.unanalyzable(
                    ctx.policy,
                    native_uncertain(
                        ctx,
                        file,
                        1,
                        "missing Package.swift manifest or target; cannot establish Swift module boundary",
                    ),
                );
            }
            _ => {}
        }
    }
    owned_swift.sort();
    if owned_swift.is_empty() {
        return Ok(diagnostics);
    }

    let parsed: Vec<_> = owned_swift
        .par_iter()
        .map(|(path, pkg_root, target)| {
            (
                path.clone(),
                pkg_root.clone(),
                target.clone(),
                parse::parse_file(path, ctx.sources),
            )
        })
        .collect();

    let mut parsed_files = BTreeMap::new();
    for (path, pkg_root, target, res) in parsed {
        match res {
            Ok(file) => {
                for (line, reason) in &file.unanalyzable {
                    diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, &path, *line, reason));
                    if !ctx.options.test(&path) {
                        broken_targets.insert((pkg_root.clone(), target.clone()));
                    }
                }
                parsed_files.insert(path, (pkg_root, target, file));
            }
            Err((line, reason)) => {
                diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, &path, line, &reason));
                if !ctx.options.test(&path) {
                    broken_targets.insert((pkg_root, target));
                }
            }
        }
    }

    let report = resolve::analyze(ctx, &facts, &parsed_files, &broken_targets);
    append_native_report(ctx, &mut diagnostics, report.unanalyzable, report.findings);
    Ok(diagnostics)
}

fn discover_packages(ctx: &NativeContext<'_>) -> Vec<String> {
    let mut seen: BTreeSet<String> = ctx.config.tests.swift.packages.iter().cloned().collect();
    for file in ctx.files {
        if !is_swift_manifest_file(file) {
            continue;
        }
        if let Some(dir) = file.parent() {
            let rel = if dir == ctx.root {
                ".".to_owned()
            } else {
                relative_slash_path(ctx.root, dir)
            };
            seen.insert(rel);
        }
    }
    seen.into_iter().collect()
}
