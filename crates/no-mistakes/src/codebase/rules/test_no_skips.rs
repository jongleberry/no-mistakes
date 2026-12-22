use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::dependencies::graph::rust_test_facts::{cargo_target_roots, CargoTargetRoots};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::test_no_skips::{
    is_native_source, scan_rust_facts, scan_source, Options, RustModuleContexts,
    RustModuleLoadError, RustModuleRootKind, RULE_ID,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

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
    let mut findings = Vec::new();
    let mut cargo_targets: Option<CargoTargetRoots> = None;
    for rule in config.rule_applications(RULE_ID) {
        anyhow::ensure!(
            !rule.include.is_empty(),
            "{RULE_ID} requires a rule-level include listing the native test files to check"
        );
        let options: Options = rule.try_rule_options()?;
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
            // Only packages with a selected skip candidate need ancestor scopes.
            let candidates = selected.iter().filter(|path| {
                path.extension().is_some_and(|ext| ext == "rs")
                    && sources
                        .rust_test_skip_facts(path)
                        .is_ok_and(|facts| facts.has_skip_candidates())
            });
            let mut load = loader();
            for target in targets.enclosing_targets(candidates, files) {
                if let Some(Ok(facts)) = load(target) {
                    contexts.add_target(target, &facts, &mut load);
                }
            }
        }
        let per_file: Vec<Result<Vec<RuleFinding>>> = selected
            .par_iter()
            .map(|path| {
                let file = relative_slash_path(root, path);
                let result = if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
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
                        .and_then(|facts| {
                            if let Some(result) = contexts.scan(&file, path, &facts, &options) {
                                return result;
                            }
                            scan_rust_facts(&file, path, &facts, &options, root_kind, &mut loader())
                        })
                } else {
                    sources
                        .read_path(path)
                        .map_err(|err| format!("{err}"))
                        .and_then(|source| scan_source(&file, path, &source, &options))
                };
                match result {
                    Ok(mut file_findings) => {
                        if let Some(message) = &rule.message {
                            for finding in &mut file_findings {
                                finding.message.clone_from(message);
                            }
                        }
                        Ok(file_findings)
                    }
                    Err(reason) => {
                        let message =
                            format!("{reason}. Repair this file so {RULE_ID} can check it.");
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
                            Ok(Vec::new())
                        } else {
                            Err(CheckInputFailure::source(file, message).into())
                        }
                    }
                }
            })
            .collect();
        for item in per_file {
            findings.extend(item?);
        }
    }
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut findings, sources);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
