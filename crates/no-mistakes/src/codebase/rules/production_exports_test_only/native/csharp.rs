mod resolve;
mod resolve_helpers;

use super::{append_native_report, native_uncertain, NativeContext};
use crate::codebase::dotnet::{
    collect_dotnet_facts_with_sources, configured_projects, DotnetConfigProject, DotnetFactMap,
};
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn check(ctx: &NativeContext<'_>) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let projects = discover_projects(ctx);
    let facts = collect_dotnet_facts_with_sources(ctx.root, ctx.files, &projects, Some(ctx.sources));

    let mut uncertain_csproj = BTreeSet::new();
    let mut seen_import_errors = BTreeSet::new();
    for (proj_path, proj) in &facts.projects {
        if let Some(err) = &proj.xml_error {
            diagnostics.unanalyzable(
                ctx.policy,
                native_uncertain(ctx, proj_path, 1, &format!("failed to parse .csproj: {err}")),
            );
            uncertain_csproj.insert(proj_path.clone());
        }
        for (import_path, err) in &proj.import_xml_errors {
            if seen_import_errors.insert(import_path.clone()) {
                let msg = format!(
                    "failed to parse imported MSBuild file `{}`: {err}",
                    relative_slash_path(ctx.root, import_path)
                );
                diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, import_path, 1, &msg));
            }
            uncertain_csproj.insert(proj_path.clone());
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
            uncertain_csproj.insert(proj_path.clone());
        }
        if !proj.skipped_imports.is_empty() {
            diagnostics.unanalyzable(
                ctx.policy,
                native_uncertain(
                    ctx,
                    proj_path,
                    1,
                    "skipped MSBuild <Import> in .csproj prevents static proof of C# build membership",
                ),
            );
            uncertain_csproj.insert(proj_path.clone());
        }
    }
    let mut broken_projects = uncertain_csproj.clone();

    let mut parsed_files = BTreeMap::new();
    for file in ctx.files {
        if file.extension().and_then(|e| e.to_str()) != Some("cs") {
            continue;
        }
        let test = ctx.options.test(file);
        if let Some((owner, facts_file)) = facts
            .files
            .get(file)
            .and_then(|f| Some((f.project.clone()?, &f.exports)))
        {
            if facts
                .projects
                .get(&owner)
                .is_some_and(|p| p.uncertain_removed_files.contains(file))
            {
                diagnostics.unanalyzable(
                    ctx.policy,
                    native_uncertain(
                        ctx,
                        file,
                        1,
                        "conditional <Compile Remove> in .csproj prevents static proof of C# build membership",
                    ),
                );
                if !test {
                    broken_projects.insert(owner);
                }
                continue;
            }
            for (line, reason) in &facts_file.unanalyzable {
                diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, file, *line, reason));
                if !test {
                    broken_projects.insert(owner.clone());
                }
            }
            parsed_files.insert(file.clone(), (owner, facts_file));
        } else if facts.unread_files.contains(file) {
            diagnostics.unanalyzable(
                ctx.policy,
                native_uncertain(ctx, file, 1, "failed to read C# source"),
            );
            if !test {
                broken_projects.extend(
                    facts
                        .projects
                        .iter()
                        .filter(|(_, p)| p.compile_files.contains(file))
                        .map(|(path, _)| path.clone()),
                );
            }
        } else if test || (ctx.options.production(file) && ctx.filter.is_match(file)) {
            let owners = containing_projects(&facts, file);
            if owners.is_empty() {
                diagnostics.unanalyzable(
                    ctx.policy,
                    native_uncertain(
                        ctx,
                        file,
                        1,
                        "missing .csproj manifest; cannot establish C# project boundary",
                    ),
                );
            } else if owners.iter().any(|p| uncertain_csproj.contains(*p)) {
                diagnostics.unanalyzable(
                    ctx.policy,
                    native_uncertain(
                        ctx,
                        file,
                        1,
                        "cannot verify C# build exclusion; owning .csproj could not be statically evaluated",
                    ),
                );
            }
        }
    }
    if parsed_files.is_empty() {
        return Ok(diagnostics);
    }

    let report = resolve::analyze(ctx, &facts, &parsed_files, &broken_projects);
    append_native_report(ctx, &mut diagnostics, report.unanalyzable, report.findings);
    Ok(diagnostics)
}

fn containing_projects<'a>(facts: &'a DotnetFactMap, file: &Path) -> Vec<&'a PathBuf> {
    let deepest = facts
        .projects
        .values()
        .filter(|proj| file.starts_with(&proj.project_dir))
        .map(|proj| proj.project_dir.components().count())
        .max();
    let Some(depth) = deepest else {
        return Vec::new();
    };
    facts
        .projects
        .iter()
        .filter(|(_, proj)| {
            file.starts_with(&proj.project_dir) && proj.project_dir.components().count() == depth
        })
        .map(|(path, _)| path)
        .collect()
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
