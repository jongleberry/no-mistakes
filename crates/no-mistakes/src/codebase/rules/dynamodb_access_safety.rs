use super::allow_audit::AllowAudit;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::{Context, Result};
use no_mistakes_dynamodb_engine::evaluate::{evaluate_facts, DynamodbAccessSafetyOptions};
use no_mistakes_dynamodb_engine::schema::DynamoSchema;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "dynamodb-access-safety";
pub type Options = DynamodbAccessSafetyOptions;

pub(super) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, files, |root, config, files, sources| {
        diagnostics_prepared(root, config, files, sources, None, false).map(|d| d.findings)
    })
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
    for rule in config.rule_applications(RULE_ID) {
        let mut app_diag = evaluate_application(root, config, rule, files, sources, session)?;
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
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let options: Options = rule.try_rule_options()?;
    options.validate()?;
    let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
    let schema = load_schema(root, &options, sources)?;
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
            Ok::<_, CheckInputFailure>((
                file.clone(),
                no_mistakes_dynamodb_engine::extract_file_facts(
                    &file,
                    &rel,
                    &source,
                    &options.custom_wrappers,
                ),
            ))
        })
        .collect();

    let mut extracted = Vec::new();
    let mut diagnostics = AnalysisDiagnostics::default();
    for result in read_results {
        match result {
            Ok((_, Some(facts))) => {
                if let Some(parse_err) = &facts.parse_error {
                    diagnostics.unanalyzable(
                        unanalyzable,
                        RuleFinding {
                            rule: RULE_ID.to_owned(),
                            file: facts.file.clone(),
                            line: 1,
                            message: format!("Cannot verify {RULE_ID}: {parse_err}"),
                            import: None,
                            target: Some("unanalyzable".to_owned()),
                            causes: Vec::new(),
                            uncovered_lines: Vec::new(),
                        },
                    );
                }
                extracted.push(facts);
            }
            Ok((_, None)) => {}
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
        audit.usage.suppress((0..options.allow_scans.len()).map(|i| i == idx));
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

fn load_schema(
    root: &Path,
    options: &Options,
    sources: &SourceStore,
) -> Result<Option<DynamoSchema>> {
    if let Some(inline) = &options.schema {
        return Ok(Some(inline.clone()));
    }
    let Some(path_str) = options.schema_path.as_deref() else {
        return Ok(None);
    };
    let resolved = crate::config::resolve(root, Path::new(path_str));
    let content = sources
        .read_source_path(&resolved)
        .with_context(|| format!("read DynamoDB schema {}", resolved.display()))?;
    DynamoSchema::parse_str(&resolved, &content).map(Some)
}

pub(crate) fn is_dynamodb_source(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(e, "rs" | "ts" | "tsx" | "js" | "jsx" | "mts" | "cts" | "mjs" | "cjs")
    })
}
