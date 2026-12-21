mod parse;
mod parse_helpers;
mod resolve;
mod resolve_helpers;

use super::{append_native_report, native_uncertain, NativeContext};
use crate::codebase::dotnet::{
    collect_dotnet_facts_with_sources, configured_projects, DotnetConfigProject,
};
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn check(ctx: &NativeContext<'_>) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let projects = discover_projects(ctx);
    let facts = collect_dotnet_facts_with_sources(ctx.root, ctx.files, &projects, Some(ctx.sources));

    let mut broken_projects = BTreeSet::new();
    for (proj_path, proj) in &facts.projects {
        if let Some(err) = &proj.xml_error {
            diagnostics.unanalyzable(
                ctx.policy,
                native_uncertain(ctx, proj_path, 1, &format!("failed to parse .csproj: {err}")),
            );
            broken_projects.insert(proj_path.clone());
        }
        if !proj.unresolved_compile_includes.is_empty() {
            diagnostics.unanalyzable(
                ctx.policy,
                native_uncertain(
                    ctx,
                    proj_path,
                    1,
                    "unresolved <Compile Include> in .csproj prevents static proof of C# consumers",
                ),
            );
            broken_projects.insert(proj_path.clone());
        }
    }

    let mut owned_cs: Vec<(PathBuf, PathBuf)> = Vec::new();
    for file in ctx.files {
        if file.extension().and_then(|e| e.to_str()) != Some("cs") {
            continue;
        }
        if let Some(owner) = facts.files.get(file).and_then(|f| f.project.clone()) {
            owned_cs.push((file.clone(), owner));
        } else if ctx.options.production(file) && ctx.filter.is_match(file) {
            diagnostics.unanalyzable(
                ctx.policy,
                native_uncertain(
                    ctx,
                    file,
                    1,
                    "missing .csproj manifest; cannot establish C# project boundary",
                ),
            );
        }
    }
    owned_cs.sort();
    if owned_cs.is_empty() {
        return Ok(diagnostics);
    }

    let parsed: Vec<_> = owned_cs
        .par_iter()
        .map(|(path, proj)| (path.clone(), proj.clone(), parse::parse_file(path, ctx.sources)))
        .collect();

    let mut parsed_files = BTreeMap::new();
    for (path, proj, res) in parsed {
        match res {
            Ok(file) => {
                for (line, reason) in &file.unanalyzable {
                    diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, &path, *line, reason));
                    if !ctx.options.test(&path) {
                        broken_projects.insert(proj.clone());
                    }
                }
                parsed_files.insert(path, (proj, file));
            }
            Err((line, reason)) => {
                diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, &path, line, &reason));
                if !ctx.options.test(&path) {
                    broken_projects.insert(proj);
                }
            }
        }
    }

    let report = resolve::analyze(ctx, &facts, &parsed_files, &broken_projects);
    append_native_report(ctx, &mut diagnostics, report.unanalyzable, report.findings);
    Ok(diagnostics)
}

fn discover_projects(ctx: &NativeContext<'_>) -> Vec<DotnetConfigProject> {
    let mut projects = configured_projects(ctx.root, &ctx.config.tests.dotnet);
    let mut seen: BTreeSet<String> = projects.iter().map(|p| p.project.clone()).collect();
    for file in ctx.files {
        if file.extension().and_then(|e| e.to_str()) != Some("csproj") {
            continue;
        }
        let rel = relative_slash_path(ctx.root, file);
        if seen.insert(rel.clone()) {
            let name = file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("project")
                .to_owned();
            projects.push(DotnetConfigProject {
                name,
                project: rel,
                include: Vec::new(),
                exclude: Vec::new(),
                test: false,
            });
        }
    }
    projects
}
