use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::complexity::{
    collect_inputs, is_ts_js_source, ComplexityDemand, RULE_ID,
};
use no_mistakes_core::codebase::rules::config_diagnostic::config_entries;
use no_mistakes_core::codebase::rules::file_diagnostics::sorted;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::baseline::{read_baseline_with, BaselineIndex, InvalidBaseline};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::file_disabled;
use no_mistakes_rules_quality::complexity::{
    evaluate_with_disabled_files, parse_complexity_baseline as parse_doc, EvaluateRequest,
    FileComplexityInput,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod deleted;
pub(super) mod options;
use deleted::deleted_rows;
use options::{applications, Application};

pub(crate) fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    _session: Option<&AnalysisSession>,
    demand_map: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    for app in applications(root, config, files)? {
        let demand = ComplexityDemand::for_optional_chaining(app.options.count_optional_chaining);
        for path in app.target_files {
            if is_ts_js_source(&path) {
                demand_map.entry(path).or_default().include(demand);
            }
        }
    }
    Ok(())
}

pub(crate) fn diagnostics_prepared(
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
    no_mistakes_core::codebase::rules::file_diagnostics::collect_prepared_applications(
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
            app.options.baseline_rows =
                super::baseline_rows(&normalized_root, baseline_file, sources);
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
    let inputs: Vec<FileComplexityInput> = collect_inputs(
        root,
        &app.target_files,
        app.options.count_optional_chaining,
        app.options.include_generated,
        facts,
        sources,
    )?
    .into_iter()
    .map(|item| FileComplexityInput {
        file: item.file,
        functions: item.functions,
        unanalyzable: item.unanalyzable,
    })
    .collect();
    let path = |rel: &str| no_mistakes_core::config::resolve(root, Path::new(rel));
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
