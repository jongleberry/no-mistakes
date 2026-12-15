mod baseline;
mod commands;
mod eval;
mod functions;
mod matchers;
mod provenance;
mod scan;

use super::config::{Language, Options};
use super::RULE_ID;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub fn check_rust_findings(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    check_rust(root, config, all_files, sources, defer_suppression).map(|out| out.findings)
}

pub fn check_rust(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let root = root.as_path();
    let mut diagnostics = AnalysisDiagnostics::default();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        if options.language != Language::Rust {
            continue;
        }
        let baseline = baseline::read(root, sources, options.baseline_file.as_deref())?;
        let (scope, _) = super::super::selected_files::rule_scope_files_with_roots(
            root,
            config,
            application,
            all_files,
        );
        let rs_files: Vec<_> =
            super::super::path_filter::filter_rule_files(root, config, application, &scope)?
                .into_iter()
                .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
                .collect();

        let outputs: Vec<_> = rs_files
            .par_iter()
            .map(|path| scan_one(root, path, sources, &options))
            .collect();

        let mut findings = Vec::new();
        let mut uncertainty = Vec::new();
        for (file_findings, file_uncertainty) in outputs {
            findings.extend(file_findings);
            uncertainty.extend(file_uncertainty);
        }

        // Partition inline-disabled findings before matching the shrink-only baseline
        // while keeping deferred suppression intact for directive auditing.
        let mut suppressed = Vec::new();
        if defer_suppression {
            let mut active = findings;
            let original = active.clone();
            super::super::suppress_rule_findings_with_sources(root, &mut active, sources);
            for candidate in original {
                if !active.contains(&candidate) {
                    suppressed.push(candidate);
                }
            }
            findings = active;
        } else {
            super::super::suppress_rule_findings_with_sources(root, &mut findings, sources);
        }

        findings.sort();
        let mut after_baseline = baseline::apply(baseline.as_ref(), findings, &uncertainty);
        after_baseline.extend(suppressed);

        let mut routed = super::super::file_diagnostics::application(
            root,
            sources,
            config,
            application,
            after_baseline,
            defer_suppression,
            InputUncertainty::Read,
        )?;
        for finding in std::mem::take(&mut routed.findings) {
            if finding.target.as_deref() == Some(provenance::UNRESOLVED) {
                super::findings::unresolved_findings(&mut diagnostics, options.unresolved_root)
                    .push(finding);
            } else {
                diagnostics.findings.push(finding);
            }
        }
        diagnostics.append(routed);
        if !uncertainty.is_empty() {
            diagnostics.append(super::super::file_diagnostics::application(
                root,
                sources,
                config,
                application,
                uncertainty,
                defer_suppression,
                InputUncertainty::ReadOrParse,
            )?);
        }
    }
    Ok(super::super::file_diagnostics::sorted(diagnostics))
}

fn scan_one(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    options: &Options,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            return (
                Vec::new(),
                vec![super::super::source_access::read_failure(
                    root, path, RULE_ID, &error,
                )],
            );
        }
    };
    let display = relative_slash_path(root, path);
    match syn::parse_file(&source) {
        Ok(parsed) => (scan::scan_file(&display, &parsed, options), Vec::new()),
        Err(error) => (
            Vec::new(),
            vec![RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: display,
                line: error.span().start().line.max(1),
                message: format!("failed to parse Rust file for {RULE_ID}: {error}"),
                import: None,
                target: Some("unanalyzable".to_string()),
            }],
        ),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
