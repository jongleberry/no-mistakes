mod prepared;
pub use prepared::prepare_rust_scans;
use prepared::selected;
pub(crate) use prepared::RustScans;
mod baseline;
use super::config::{Language, Options};
use super::RULE_ID;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_no_live_repository_scan::rust::{
    baseline::apply, scan_source, UNRESOLVED,
};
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
    check_matching(root, config, all_files, sources, defer_suppression, |l| {
        l == Language::Rust
    })
}

pub fn check_native_findings(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    check_native(root, config, all_files, sources, defer_suppression).map(|out| out.findings)
}

pub fn check_native(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    check_matching(
        root,
        config,
        all_files,
        sources,
        defer_suppression,
        Language::is_native,
    )
}

fn check_matching(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    include_lang: fn(Language) -> bool,
) -> Result<AnalysisDiagnostics> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let root = root.as_path();
    let mut diagnostics = AnalysisDiagnostics::default();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        if !include_lang(options.language) {
            continue;
        }
        let baseline = baseline::read(root, sources, options.baseline_file.as_deref())?;
        let target_files = if options.language == Language::Rust {
        sources.record_rust_parse();
            selected(root, config, application, all_files)?
        } else {
            let ext = options.language.extension().unwrap_or("rs");
            let (scope, _) = super::super::selected_files::rule_scope_files_with_roots(
                root, config, application, all_files,
            );
            super::super::path_filter::filter_rule_files(root, config, application, &scope)?
                .into_iter()
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ext))
                .collect()
        };
        let outputs: Vec<_> = target_files
            .par_iter()
            .map(|path| {
                if options.language == Language::Rust {
        sources.record_rust_parse();
                    sources
                        .rust_scans
                        .get()
                        .and_then(|plan| plan.output(root, path, &application.options))
                        .unwrap_or_else(|| scan_one(root, path, sources, &options))
                } else {
                    scan_one(root, path, sources, &options)
                }
            })
            .collect();
        let (mut findings, mut uncertainty) = (Vec::new(), Vec::new());
        for (file_findings, file_uncertainty) in outputs {
            findings.extend(file_findings);
            uncertainty.extend(file_uncertainty);
        }
        // Partition inline-disabled findings before matching the shrink-only baseline
        // while keeping deferred suppression intact for directive auditing.
        let mut suppressed = Vec::new();
        if defer_suppression {
            let original = findings.clone();
            super::super::suppress_rule_findings_with_sources(root, &mut findings, sources);
            suppressed.extend(original.into_iter().filter(|f| !findings.contains(f)));
        } else {
            super::super::suppress_rule_findings_with_sources(root, &mut findings, sources);
        }
        findings.sort();
        let mut after_baseline = apply(baseline.as_ref(), findings, &uncertainty);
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
            if finding.target.as_deref() == Some(UNRESOLVED) {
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
                vec![super::super::source_access::read_failure(root, path, RULE_ID, &error)],
            );
        }
    };
    let display = relative_slash_path(root, path);
    if options.language == Language::Rust {
        sources.record_rust_parse();
        scan_source(display, &source, options)
    } else {
        no_mistakes_rules_testing::test_no_live_repository_scan::native::scan_source(
            options.language,
            display,
            &source,
            options,
        )
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
