use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::test_no_skips::{
    is_native_source, scan_source, scan_source_with_loader, Options, RULE_ID,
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
        let per_file: Vec<Result<Vec<RuleFinding>>> = selected
            .par_iter()
            .map(|path| {
                let file = relative_slash_path(root, path);
                let mut load_file = |candidate: &Path| {
                    let normalized = crate::codebase::ts_resolver::normalize_path(candidate);
                    if !normalized.starts_with(&normalized_root) {
                        return None;
                    }
                    match sources.read_path(&normalized) {
                        Ok(text) => Some(Ok((*text).to_string())),
                        Err(err)
                            if matches!(
                                err.kind(),
                                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                            ) =>
                        {
                            None
                        }
                        Err(err) => Some(Err(err.to_string())),
                    }
                };
                let result = sources
                    .read_path(path)
                    .map_err(|err| format!("{err}"))
                    .and_then(|source| {
                        scan_source_with_loader(&file, path, &source, &options, &mut load_file)
                    });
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
