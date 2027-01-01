use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::{
    cargo_target_roots, CargoTargetRoots,
};
use no_mistakes_core::codebase::rules::analysis_policy::unanalyzable_or_advise;
use no_mistakes_core::codebase::rules::rule_set::TestNoSkipsRule;
use no_mistakes_core::codebase::rules::select_with_scope;
use no_mistakes_core::codebase::rules::test_no_skips::validate_include;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics};
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use no_mistakes_rules_testing::test_no_skips::{
    is_native_source, scan_rust_facts_partial, scan_source, JudgedSkips, Options,
    RustModuleContexts, RustModuleLoadError, RustModuleRootKind, RULE_ID,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) mod additional;
mod mounts;
mod swift;

pub(super) const RULE: TestNoSkipsRule = TestNoSkipsRule {
    diagnostics_prepared,
};

fn diagnostics_prepared(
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
        let (selected, _) = select_with_scope(
            root,
            config,
            rule,
            files,
            sources,
            is_native_source,
            |_, _, _| Ok(()),
        )?;
        let normalized_root = normalize_path(root);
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
        let bases =
            additional::Bases::new(root, &selected, sources, &options.python_test_bases, false);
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
                    additional::collect(&bases, path, sources)
                        .map(|cases| cases.findings(&file, &options, &mut unknown))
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
                if gap.is_none() {
                    gap = mounts::manifest_gap(root, targets, path);
                }
                if let Some(reason) = gap {
                    let message = no_mistakes_rule_kernel::syntax::unparsed_file_message(
                        &reason,
                        &format!("{RULE_ID} can check it"),
                    );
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
                        finding.message =
                            with_message(Some(message), std::mem::take(&mut finding.message));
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
        suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    Ok(sorted(diagnostics))
}
