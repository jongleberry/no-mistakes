use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod coverage_scope;
use no_mistakes_rules_quality::package_json_workspace_coverage::{package_findings, patterns};
use patterns::{covered_workspace_dirs, normalize_relative_path};

pub(crate) use no_mistakes_rules_quality::package_json_workspace_coverage::Options;
pub use no_mistakes_rules_quality::package_json_workspace_coverage::RULE_ID;

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    super::source_access::collect_parallel_diagnostics(config, RULE_ID, |rule| {
        let opts: Options = rule.try_rule_options()?;
        let files =
            super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            "allowlist",
            opts.allowlist.len(),
        );
        let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &files);
        let Scan { workspace, packages } = scan(root, &opts, &files, all_files, sources)?;
        let mut findings = packages;
        // An entry names a package, so it never hides a problem of the workspace configuration.
        findings.retain(|finding| {
            !audit.usage.suppress(
                opts.allowlist
                    .iter()
                    .map(|entry| normalize_relative_path(entry) == finding.file),
            )
        });
        findings.extend(workspace);
        super::sort_findings::sort_by_file_and_message(&mut findings);
        findings.extend(audit.finish_files(
            |index| {
                let entry = normalize_relative_path(&opts.allowlist[index]);
                scope.exact(&entry)
                    && entry.ends_with("/package.json")
                    && sources
                        .parse_json_path(&crate::config::resolve(root, Path::new(&entry)))
                        .is_ok()
                    && patterns::path_under_package_roots(
                        entry.trim_end_matches("/package.json"),
                        &opts.package_roots,
                    )
            },
            |index| {
                let file = normalize_relative_path(&opts.allowlist[index]);
                if file.ends_with("/package.json")
                    && patterns::path_under_package_roots(
                        file.trim_end_matches("/package.json"),
                        &opts.package_roots,
                    )
                {
                    file
                } else {
                    String::new()
                }
            },
            |index| opts.allowlist[index].clone(),
        ));
        // Keep this rule's per-finding text; shared file_diagnostics routing would replace it with `rule.message`.
        let mut without_message = rule.clone();
        without_message.message = None;
        super::file_diagnostics::application(
            root,
            sources,
            config,
            &without_message,
            findings,
            defer_suppression,
            super::file_diagnostics::InputUncertainty::ReadOrParse,
        )
    })
}

#[derive(Default)]
struct Scan {
    workspace: Vec<RuleFinding>,
    packages: Vec<RuleFinding>,
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Scan> {
    // Without package roots only declared entries are judged, and an empty
    // workspace file declares none.
    if opts.package_roots.is_empty() && coverage_scope::empty_pnpm_workspace(root, sources) {
        return Ok(Scan::default());
    }

    let coverage_scope::WorkspaceCoverage {
        findings: workspace,
        workspace_globs,
        workspace_dirs,
    } = coverage_scope::resolve_workspace(root, files, all_files, sources, &opts.package_roots)?;
    let covered_workspace_dirs = covered_workspace_dirs(root, files, &workspace_globs)?;
    let allowlist = HashSet::new();
    let mut packages = Vec::new();

    for path in files {
        if path.file_name().and_then(|name| name.to_str()) != Some("package.json") {
            continue;
        }
        use crate::codebase::ts_source::JsonLoadError;
        let (manifest, unparsed) = if opts.require_named_package {
            match sources.parse_json_path(path) {
                Ok(value) => (Some(value), None),
                // Git can still list a file that is gone from disk.
                Err(JsonLoadError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                    (None, None)
                }
                Err(error) => {
                    let line = match &error {
                        JsonLoadError::Syntax(error) => error.line().max(1),
                        JsonLoadError::Io(_) => 1,
                    };
                    (None, Some((line, error.to_string())))
                }
            }
        } else {
            (None, None)
        };
        packages.extend(package_findings(
            root,
            opts,
            path,
            || manifest.clone(),
            unparsed,
            &no_mistakes_rules_quality::package_json_workspace_coverage::CoverageSets {
                allowlist: &allowlist,
                workspace_dirs: &workspace_dirs,
                covered_workspace_dirs: &covered_workspace_dirs,
            },
        ));
    }
    Ok(Scan {
        workspace,
        packages,
    })
}

#[cfg(test)]
mod tests;
