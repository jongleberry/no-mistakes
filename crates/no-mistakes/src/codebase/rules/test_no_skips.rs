use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::dependencies::graph::rust_test_facts::{cargo_target_roots, CargoTargetRoots};
use crate::codebase::rules::analysis_policy::unanalyzable_or_advise;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::test_no_skips::{
    is_native_source, scan_rust_facts, scan_source, Options, RustModuleContexts,
    RustModuleLoadError, RustModuleRootKind, RULE_ID,
};
use no_mistakes_rules_testing::test_no_skips::{scan_rust_facts_partial, JudgedSkips};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) mod additional;
mod mounts;
mod swift;

pub(super) fn validate_include(rule: &RuleDef) -> Result<()> {
    anyhow::ensure!(
        !rule.include.is_empty(),
        "{RULE_ID} requires a rule-level include listing the native test files to check"
    );
    Ok(())
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    check_prepared(root, config, files, &sources, None, false)
}

pub(super) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, files, sources, session, defer_suppression)
        .map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut cargo_targets: Option<CargoTargetRoots> = None;
    for rule in config.rule_applications(RULE_ID) {
        validate_include(rule)?;
        let options: Options = rule.try_rule_options()?;
        let policy = unanalyzable_or_advise(config, rule)?;
        let (selected, _) = super::selected_files::select_with_scope(
            root,
            config,
            rule,
            files,
            sources,
            is_native_source,
            |_, _, _| Ok(()),
        )?;
        let normalized_root = crate::codebase::ts_resolver::normalize_path(root);
        let has_rust = selected
            .iter()
            .any(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"));
        let targets: Option<&CargoTargetRoots> = if has_rust {
            Some(&*cargo_targets.get_or_insert_with(|| cargo_target_roots(root, files, sources)))
        } else {
            None
        };
        let loader = || {
            |candidate: &Path| {
                if !candidate.starts_with(&normalized_root) {
                    return None;
                }
                sources.optional_rust_test_skip_facts(candidate)
            }
        };
        let mut contexts = RustModuleContexts::default();
        if let Some(targets) = targets {
            mounts::collect(
                targets,
                &selected,
                files,
                sources,
                &mut contexts,
                &mut loader(),
            );
        }
        let bases = additional::Bases::new(&selected, sources);
        let swift = swift::judge(root, &selected, sources, &options);
        let per_file: Vec<Result<JudgedSkips>> = selected
            .par_iter()
            .map(|path| {
                let file = relative_slash_path(root, path);
                let mut gap = None;
                let mut unknown = Vec::new();
                let result = if let Some(judged) = swift.get(path) {
                    judged.clone().map(|judged| {
                        unknown = judged.unknown;
                        judged.findings
                    })
                } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                    let root_kind =
                        targets.map_or(RustModuleRootKind::Standalone, |t| t.classify(path));
                    sources
                        .rust_test_skip_facts(path)
                        .map_err(|err| match err {
                            RustModuleLoadError::Read(msg) => msg,
                            RustModuleLoadError::Parse(msg) => {
                                format!("failed to parse Rust file: {msg}")
                            }
                        })
                        .map(|facts| {
                            if let Some(findings) =
                                contexts.scan(&file, path, &facts, &options, &mut gap)
                            {
                                return findings;
                            }
                            scan_rust_facts_partial(
                                &file,
                                path,
                                &facts,
                                &options,
                                root_kind,
                                &mut loader(),
                                &mut gap,
                            )
                        })
                } else if additional::supports(path) {
                    additional::collect(&bases, path, sources).map(|cases| cases.findings(&file, &options, &mut unknown))
                } else {
                    sources
                        .read_path(path)
                        .map_err(|err| format!("{err}"))
                        .and_then(|source| scan_source(&file, path, &source, &options))
                };
                let mut file_findings = result.unwrap_or_else(|reason| {
                    gap = Some(reason);
                    Vec::new()
                });
                if gap.is_none() { gap = mounts::manifest_gap(root, targets, path); }
                if let Some(reason) = gap {
                    let message = no_mistakes_rule_kernel::syntax::unparsed_file_message(&reason, &format!("{RULE_ID} can check it"));
                    if let Some(session) =
                        session.filter(|session| session.partial_checks_enabled())
                    {
                        session.record_check_failure(CheckFailure {
                            consumer: RULE_ID.into(),
                            file: Some(PathBuf::from(&file)),
                            property: None,
                            message,
                        });
                        session.record_check_file_analysis_gap(RULE_ID, path);
                    } else {
                        return Err(CheckInputFailure::source(file, message).into());
                    }
                }
                if let Some(message) = &rule.message {
                    for finding in file_findings.iter_mut().chain(&mut unknown) {
                        finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
                    }
                }
                Ok(JudgedSkips {
                    findings: file_findings,
                    unknown,
                })
            })
            .collect();
        for item in per_file {
            let judged = item?;
            diagnostics.findings.extend(judged.findings);
            for finding in judged.unknown {
                diagnostics.unanalyzable(policy, finding);
            }
        }
    }
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    Ok(sorted(diagnostics))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
