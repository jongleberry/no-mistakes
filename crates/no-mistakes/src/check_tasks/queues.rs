use super::CheckTask;
use anyhow::Result;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::rules::allow_audit::QueueAuditResult;
use no_mistakes::codebase::rules::{
    suppress_domain_findings_with_sources, RuleFinding, SuppressionTarget,
};
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes::queue::{
    format_aggregate_warning, is_check_warning, CheckFinding, Diagnostic, DiagnosticKind,
};

pub fn run_queue_check(
    root: &std::path::Path,
    prepared_tsconfig_catalog: &std::sync::Arc<no_mistakes::codebase::ts_resolver::TsConfigCatalog>,
    enabled: bool,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
    sources: &SourceStore,
) -> Result<(CheckTask<Vec<CheckFinding>>, QueueAuditResult)> {
    let policy = config
        .queues
        .unanalyzable
        .or(config.unanalyzable)
        .unwrap_or(Unanalyzable::Advise);
    let (result, duration) = no_mistakes::diagnostics::measure_if_enabled(
        "analysis.queues",
        no_mistakes::diagnostics::TimingKind::Parallel,
        || -> Result<_> {
            Ok(if enabled {
                let (mut report, audit) =
                    no_mistakes::queue::analyze_project_with_prepared_facts_and_catalog_and_session_for_check(
                        root,
                        prepared_tsconfig_catalog,
                        config,
                        facts,
                        session,
                        sources,
                    )?;
                if !config.queue_topology_configured() {
                    report.check.retain(CheckFinding::is_standalone_policy);
                    report.diagnostics.retain(Diagnostic::is_standalone_policy);
                }
                let (policy_notes, other): (Vec<_>, Vec<_>) =
                    report.diagnostics.into_iter().partition(|d| {
                        matches!(
                            d.kind,
                            DiagnosticKind::PolicyNote
                                | DiagnosticKind::MessengerGap
                                | DiagnosticKind::KafkaGap
                        )
                    });
                let mut warnings: Vec<_> = other.into_iter().filter(is_check_warning).collect();
                let suppressed = suppress_domain_findings_with_sources(
                    root,
                    &mut warnings,
                    sources,
                    |diagnostic| SuppressionTarget {
                        domain: "queues",
                        rule: "queues-check",
                        file: &diagnostic.file,
                        line: Some(diagnostic.line),
                        reason: &diagnostic.message,
                        identity: None,
                    },
                );
                let mut advisories = Vec::new();
                for note in policy_notes {
                    match policy {
                        Unanalyzable::Ignore => {}
                        Unanalyzable::Advise => advisories.push(RuleFinding {
                            causes: Vec::new(),
                            uncovered_lines: Vec::new(),
                            rule: "queues-check".to_string(),
                            file: note.file,
                            line: note.line,
                            message: note.message,
                            import: None,
                            target: Some("unanalyzable".to_string()),
                        }),
                        Unanalyzable::Report | Unanalyzable::Error => {
                            report.check.push(CheckFinding {
                                kind: "unanalyzable".to_string(),
                                file: note.file,
                                line: note.line,
                                queue_file: None,
                                queue_name: None,
                                job: None,
                                message: note.message,
                                severity: None,
                            });
                        }
                    }
                }
                if matches!(policy, Unanalyzable::Report | Unanalyzable::Error) {
                    report.check.sort();
                    report.check.dedup();
                }
                let analysis_warnings = warnings.iter().map(format_aggregate_warning).collect();
                (
                    report.check,
                    advisories,
                    analysis_warnings,
                    suppressed,
                    audit,
                )
            } else {
                (
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    QueueAuditResult::default(),
                )
            })
        },
    );
    let (findings, advisories, analysis_warnings, pre_suppressed, audit) = result?;
    Ok((
        CheckTask {
            findings,
            pre_suppressed,
            react_suppression_targets: Vec::new(),
            suppression_sources: Vec::new(),
            advisories,
            analysis_warnings,
            warning: None,
            duration,
        },
        audit,
    ))
}
