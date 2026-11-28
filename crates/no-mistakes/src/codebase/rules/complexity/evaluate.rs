use super::options::{applications, is_rust_source, is_ts_js_source, Application};
use super::{required_files, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap, CheckFactPlan,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Result};
use no_mistakes_metrics::collect_rust_complexity;
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BaselineIndex, InvalidBaseline};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, unanalyzable_source};
use no_mistakes_rules_quality::complexity::{evaluate, EvaluateRequest, FileComplexityInput};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[doc(hidden)]
pub fn diagnostics_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<AnalysisDiagnostics> {
    let complexity_paths = required_files(root, config, files)?;
    let sources = crate::codebase::rules::source_store_for_files(files);
    let ts_targets: Vec<PathBuf> = complexity_paths.keys().cloned().collect();
    let plan = CheckFactPlan {
        complexity_paths,
        ..Default::default()
    };
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        ts_targets,
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    diagnostics_prepared(root, config, files, Some(&facts), &sources, None, false)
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
    let normalized_root = normalize_path(root);
    let apps = applications(&normalized_root, config, files)?;
    crate::codebase::rules::file_diagnostics::collect_prepared_applications(
        RULE_ID,
        &normalized_root,
        apps,
        sources,
        session,
        defer_suppression,
        |app| check_application(&normalized_root, app, facts, sources),
    )
}

pub(super) fn check_application(
    root: &Path,
    app: Application<'_>,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<AnalysisDiagnostics> {
    let baseline_doc = match app.options.baseline_file.as_deref() {
        Some(file) => match read_baseline_file(root, RULE_ID, file, sources) {
            Ok(doc) => Some(doc),
            Err(error) if error.is::<InvalidBaseline>() => {
                let mut diagnostics = AnalysisDiagnostics::default();
                diagnostics.findings.push(RuleFinding {
                    rule: RULE_ID.to_string(),
                    file: file.to_string(),
                    line: 1,
                    message: format!(
                        "{error:#}. Repair the baseline file before evaluating complexity"
                    ),
                    import: None,
                    target: Some("invalid-baseline".to_string()),
                    causes: Vec::new(),
                });
                return Ok(diagnostics);
            }
            Err(error) => return Err(error),
        },
        None => None,
    };
    let baseline = BaselineIndex::build(RULE_ID, baseline_doc.as_ref(), &app.options.exceptions)?;
    let inputs = collect_inputs(
        root,
        &app.target_files,
        app.options.count_optional_chaining,
        facts,
        sources,
    )?;
    let in_scope = |rel: &str| app.filter.is_match(&root.join(rel));
    Ok(evaluate(EvaluateRequest {
        files: &inputs,
        options: &app.options,
        baseline: &baseline,
        baseline_file: app.options.baseline_file.as_deref(),
        unanalyzable_policy: app.unanalyzable,
        custom_message: app.message,
        in_scope: &in_scope,
    }))
}

pub(super) fn collect_inputs(
    root: &Path,
    files: &[PathBuf],
    count_optional_chaining: bool,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<Vec<FileComplexityInput>> {
    files
        .par_iter()
        .filter(|path| is_ts_js_source(path) || is_rust_source(path))
        .map(|path| collect_single_file(root, path, count_optional_chaining, facts, sources))
        .collect()
}

fn collect_single_file(
    root: &Path,
    path: &Path,
    count_optional_chaining: bool,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<FileComplexityInput> {
    let file = relative_slash_path(root, path);
    if is_ts_js_source(path) {
        let Some(file_facts) = facts.and_then(|facts| facts.ts.get(path)) else {
            bail!("{RULE_ID}: missing prepared facts for {file}");
        };
        if file_facts.parse_error.is_some() {
            return Ok(FileComplexityInput {
                file,
                functions: Vec::new(),
                unanalyzable: Some(unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    "failed to parse TS/JS source",
                )),
            });
        }
        let collected = if count_optional_chaining {
            file_facts.complexity.optional_chaining.as_ref()
        } else {
            file_facts.complexity.standard.as_ref()
        };
        let Some(functions) = collected else {
            bail!("{RULE_ID}: missing prepared complexity projection for {file}");
        };
        return Ok(FileComplexityInput {
            file,
            functions: functions.clone(),
            unanalyzable: None,
        });
    }
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            return Ok(FileComplexityInput {
                file,
                functions: Vec::new(),
                unanalyzable: Some(read_failure(root, path, RULE_ID, &error)),
            });
        }
    };
    match collect_rust_complexity(&source, &file) {
        Ok(functions) => Ok(FileComplexityInput {
            file,
            functions,
            unanalyzable: None,
        }),
        Err(error) => Ok(FileComplexityInput {
            file,
            functions: Vec::new(),
            unanalyzable: Some(unanalyzable_source(
                root,
                path,
                RULE_ID,
                format!("failed to parse Rust source: {error}"),
            )),
        }),
    }
}
