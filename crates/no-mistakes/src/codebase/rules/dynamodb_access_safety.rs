use super::allow_audit::AllowAudit;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_dynamodb_engine::evaluate::{evaluate_facts, DynamodbAccessSafetyOptions};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) mod factories;
mod scans;
pub(crate) use scans::normalized_wrappers;
pub use scans::required_scans;

pub const RULE_ID: &str = "dynamodb-access-safety";
pub type Options = DynamodbAccessSafetyOptions;

pub(super) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let scans = required_scans(root, config, files, &sources)?;
    let facts = (!scans.is_empty()).then(|| {
        let target_files: Vec<PathBuf> = scans.keys().cloned().collect();
        let plan = CheckFactPlan {
            dynamodb_access_safety_scans: scans,
            ..Default::default()
        };
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            target_files,
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        )
    });
    diagnostics_prepared(root, config, files, facts.as_ref(), &sources, None, false)
        .map(|d| d.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let mut app_diag = evaluate_application(root, config, rule, files, facts, sources, session)?;
        if let Some(prefix) = rule.message.as_deref() {
            for f in app_diag.findings.iter_mut().chain(app_diag.advisories.iter_mut()) {
                if f.rule == RULE_ID {
                    f.message = format!("{prefix}: {}", f.message);
                }
            }
        }
        diagnostics.append(app_diag);
    }
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    super::sort_findings(&mut diagnostics.findings);
    super::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

fn evaluate_application(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let options: Options = rule.try_rule_options()?;
    options.validate()?;
    let wrappers = scans::normalized_wrappers(&options.custom_wrappers);
    let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
    let schema = scans::load_schema(root, &options, sources)?;
    let mut selected = super::selected_rule_files_matching_with_sources(
        root,
        config,
        rule,
        files,
        sources,
        is_dynamodb_source,
    )?;
    super::path_filter::retain_scoped(
        root,
        RULE_ID,
        &options.include,
        &options.exclude,
        &mut selected,
    )?;

    let resolver = factories::resolver(files, session);
    let read_results: Vec<_> = selected
        .into_par_iter()
        .map(|file| {
            let rel = relative_slash_path(root, &file);
            let source = sources.read_source_path(&file).map_err(|_| {
                CheckInputFailure::source(
                    &rel,
                    "Could not read source file for DynamoDB analysis. Restore the file and check permissions.",
                )
            })?;
            let fact = if file.extension().and_then(|e| e.to_str()) == Some("rs") {
                Ok(scans::rust_facts_from_source(&rel, &source, &wrappers))
            } else {
                scans::extract_ts_from_facts(&file, &rel, &source, &wrappers, facts, &resolver)
            };
            Ok::<_, CheckInputFailure>((file, fact))
        })
        .collect();

    let mut extracted = Vec::new();
    let mut diagnostics = AnalysisDiagnostics::default();
    for result in read_results {
        match result {
            Ok((_, Ok(file_facts))) => scans::push_facts(&file_facts, unanalyzable, &mut extracted, &mut diagnostics),
            Ok((_, Err(err))) => return Err(err),
            Err(error) => {
                let Some(session) = session else {
                    return Err(error.into());
                };
                session.record_check_failure(CheckFailure {
                    consumer: RULE_ID.to_owned(),
                    file: error.file,
                    property: error.property,
                    message: error.message,
                });
            }
        }
    }

    let evaluated = evaluate_facts(RULE_ID, &extracted, schema.as_ref(), &options)?;
    for finding in evaluated.unanalyzable {
        diagnostics.unanalyzable(unanalyzable, finding);
    }
    diagnostics.findings.extend(evaluated.findings);
    diagnostics.advisories.extend(evaluated.advisories);
    let audit = AllowAudit::new(
        root, config, rule, Some(sources), "allowScans", options.allow_scans.len(),
    );
    for idx in evaluated.used_allow_indices {
        audit.usage.suppress((0..options.allow_scans.len()).map(|i| i == idx));
    }
    diagnostics.findings.extend(audit.finish(
        |_| true,
        |idx| {
            let e = &options.allow_scans[idx];
            e.table.as_deref().or(e.file.as_deref()).or(e.glob.as_deref()).unwrap_or("allowScans").to_owned()
        },
    ));
    Ok(diagnostics)
}

pub(crate) fn is_dynamodb_source(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(e, "rs" | "ts" | "tsx" | "js" | "jsx" | "mts" | "cts" | "mjs" | "cjs")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
