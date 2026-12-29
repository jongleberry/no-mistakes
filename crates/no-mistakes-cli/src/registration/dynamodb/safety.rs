use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::rules::allow_audit::AllowAudit;
use no_mistakes_core::codebase::rules::{
    sort_findings, source_store_for_files, suppress_rule_findings_with_sources,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_dynamodb_engine::evaluate::{evaluate_fact_refs, DynamodbAccessSafetyOptions};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) mod factories;
mod prepared;
pub(crate) use prepared::language;
mod scans;
pub(crate) use scans::normalized_wrappers;
pub use scans::required_scans;

pub const RULE_ID: &str = no_mistakes_core::codebase::rules::dynamodb_access_safety::RULE_ID;
pub type Options = DynamodbAccessSafetyOptions;

pub(super) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    let scans = required_scans(root, config, files, &sources)?;
    let facts = (!scans.is_empty()).then(|| {
        let target_files: Vec<PathBuf> = scans.keys().cloned().collect();
        let plan = CheckFactPlan {
            dynamodb_access_safety_scans: scans,
            ..Default::default()
        };
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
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
    for app in prepared::applications(root, config, files, facts, sources, session)? {
        let rule = app.rule;
        let mut app_diag = evaluate_application(root, config, app, sources)?;
        if let Some(prefix) = rule.message.as_deref() {
            for f in app_diag
                .findings
                .iter_mut()
                .chain(app_diag.advisories.iter_mut())
            {
                if f.rule == RULE_ID {
                    f.message = with_message(Some(prefix), std::mem::take(&mut f.message));
                }
            }
        }
        diagnostics.append(app_diag);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

fn evaluate_application(
    root: &Path,
    config: &NoMistakesConfig,
    app: prepared::Application<'_>,
    sources: &SourceStore,
) -> Result<AnalysisDiagnostics> {
    let prepared::Application {
        rule,
        options,
        facts,
    } = app;
    let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
    let schema = scans::load_schema(root, &options, sources)?;
    let mut diagnostics = AnalysisDiagnostics::default();
    for file in &facts {
        scans::report_parse_failure(file, unanalyzable, &mut diagnostics);
    }

    let evaluated = evaluate_fact_refs(
        RULE_ID,
        facts.iter().map(Arc::as_ref),
        schema.as_ref(),
        &options,
    )?;
    for finding in evaluated.unanalyzable {
        diagnostics.unanalyzable(unanalyzable, finding);
    }
    diagnostics.findings.extend(evaluated.findings);
    diagnostics.advisories.extend(evaluated.advisories);
    let audit = AllowAudit::new(
        root,
        config,
        rule,
        Some(sources),
        "allowScans",
        options.allow_scans.len(),
    );
    for idx in evaluated.used_allow_indices {
        audit
            .usage
            .suppress((0..options.allow_scans.len()).map(|i| i == idx));
    }
    diagnostics.findings.extend(audit.finish(
        |_| true,
        |idx| {
            let e = &options.allow_scans[idx];
            e.table
                .as_deref()
                .or(e.file.as_deref())
                .or(e.glob.as_deref())
                .unwrap_or("allowScans")
                .to_owned()
        },
    ));
    Ok(diagnostics)
}

pub(crate) fn is_dynamodb_source(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e,
            "cs" | "swift"
                | "go"
                | "py"
                | "rs"
                | "ts"
                | "tsx"
                | "js"
                | "jsx"
                | "mts"
                | "cts"
                | "mjs"
                | "cjs"
        )
    })
}

#[cfg(test)]
mod tests;
