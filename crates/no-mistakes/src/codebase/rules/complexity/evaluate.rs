use super::options::{applications, is_rust_source, is_ts_js_source, Application};
use super::RULE_ID;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::config_diagnostic::{baseline_rows, config_entries};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Result};
mod deleted;
mod native_input;
mod rust_input;
use deleted::deleted_rows;
use native_input::native_input;
use no_mistakes_rule_kernel::baseline::{read_baseline_with, BaselineIndex, InvalidBaseline};
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, unanalyzable_source};
use no_mistakes_rule_kernel::suppression::file_disabled;
use no_mistakes_rules_quality::complexity::{
    evaluate_with_disabled_files, parse_complexity_baseline as parse_doc, EvaluateRequest,
    FileComplexityInput,
};
use rayon::prelude::*;
use rust_input::rust_input;
use std::path::{Path, PathBuf};
#[doc(hidden)]
pub fn diagnostics_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<AnalysisDiagnostics> {
    super::super::quality_metrics::diagnostics_with_files(root, config, files, diagnostics_prepared)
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
        |mut app| {
            app.target_files.retain(|path| !sources.listed(path));
            app.options.config = config_entries(&normalized_root, config, sources, app.rule);
            let baseline_file = app.options.baseline_file.as_deref();
            app.options.baseline_rows = baseline_rows(&normalized_root, baseline_file, sources);
            check_application(&normalized_root, config, app, facts, sources, session)
        },
    )
}

fn check_application(
    root: &Path,
    config: &NoMistakesConfig,
    app: Application<'_>,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let baseline_doc = match app.options.baseline_file.as_deref() {
        Some(file) => match read_baseline_with(root, RULE_ID, file, sources, parse_doc) {
            Ok(doc) => Some(doc),
            Err(error) if error.is::<InvalidBaseline>() => {
                let mut diagnostics = AnalysisDiagnostics::default();
                diagnostics.findings.push(RuleFinding {
                    rule: RULE_ID.to_string(),
                    file: file.to_string(),
                    line: 1,
                    message: app.rule.with_message(format!(
                        "{error:#}. Repair the baseline file before evaluating complexity"
                    )),
                    import: None,
                    target: Some("invalid-baseline".to_string()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                });
                return Ok(diagnostics);
            }
            Err(error) => return Err(error),
        },
        None => None,
    };
    let baseline = BaselineIndex::build(
        RULE_ID,
        baseline_doc.as_ref().map(|doc| &doc.functions),
        &app.options.exceptions,
    )?;
    let inputs = collect_inputs(
        root,
        &app.target_files,
        app.options.count_optional_chaining,
        facts,
        sources,
    )?;
    let path = |rel: &str| crate::config::resolve(root, Path::new(rel));
    let in_scope = |rel: &str| app.filter.is_match(&path(rel)) && !sources.listed(&path(rel));
    let request = EvaluateRequest {
        files: &inputs,
        options: &app.options,
        baseline: &baseline,
        file_totals: baseline_doc.as_ref().map(|doc| &doc.totals),
        baseline_file: app.options.baseline_file.as_deref(),
        unanalyzable_policy: app.unanalyzable,
        custom_message: app.rule.message.as_deref(),
        in_scope: &in_scope,
    };
    let mut output =
        evaluate_with_disabled_files(request, &|file| file_disabled(root, file, RULE_ID, sources));
    let deleted = deleted_rows(root, config, &app, sources, session, baseline_doc.as_ref());
    output.findings.extend(deleted);
    Ok(sorted(output))
}

pub(in crate::codebase::rules) fn collect_inputs(
    root: &Path,
    files: &[PathBuf],
    count_optional_chaining: bool,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<Vec<FileComplexityInput>> {
    files
        .par_iter()
        .filter(|path| super::is_supported_source(path))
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
        if let Some(reason) = &file_facts.parse_error {
            let mut finding =
                unanalyzable_source(root, path, RULE_ID, "failed to parse TS/JS source");
            if SourceStore::is_skip_reason(reason) {
                finding.message = format!("cannot verify {RULE_ID}: {reason}");
            }
            return Ok(FileComplexityInput {
                file,
                functions: Vec::new(),
                unanalyzable: vec![finding],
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
            unanalyzable: Vec::new(),
        });
    }
    let ext = path.extension().and_then(|e| e.to_str());
    let read = if matches!(ext, Some("py" | "php" | "rb" | "java" | "kt" | "kts")) {
        crate::codebase::lang_frontends::source_text::read_frontend_source(path, sources)
    } else {
        sources.read_path(path)
    };
    let source = match read {
        Ok(source) => source,
        Err(error) => {
            return Ok(FileComplexityInput {
                file,
                functions: Vec::new(),
                unanalyzable: vec![read_failure(root, path, RULE_ID, &error)],
            });
        }
    };
    if !is_rust_source(path) {
        let result = sources.native_complexity(path, &source, &file, count_optional_chaining);
        return Ok(native_input(root, path, file, result));
    }
    let result = sources.rust_complexity(path, &source, &file);
    Ok(rust_input(root, path, file, result))
}
