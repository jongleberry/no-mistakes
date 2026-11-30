use super::complexity::{collect_inputs, is_supported_source, is_ts_source, ComplexityDemand};
use super::path_filter::RulePathFilter;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap, CheckFactPlan,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::crap::{
    evaluate_with_diagnostic_filter, CompiledCrapOptions, CrapRuleOptions, EvaluateRequest,
    LineCoverage,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod scope;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
use scope::Selection;

pub const RULE_ID: &str = "crap";

pub(super) fn validate_options(options: CrapRuleOptions) -> Result<CompiledCrapOptions> {
    CompiledCrapOptions::compile(options)
}

pub(super) fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    demands: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    for rule in config.rule_applications(RULE_ID) {
        let options = validate_options(rule.try_rule_options()?)?;
        let demand =
            ComplexityDemand::for_optional_chaining(options.limits.count_optional_chaining);
        let filter = RulePathFilter::new(root, config, rule)?;
        for path in files
            .iter()
            .filter(|path| is_ts_source(path) && filter.is_match(path))
        {
            demands
                .entry(normalize_path(path))
                .or_default()
                .include(demand);
        }
    }
    Ok(())
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let complexity_paths = super::complexity::required_files(root, config, files)?;
    let sources = super::source_store_for_files(files);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        complexity_paths.keys().cloned().collect(),
        Vec::new(),
        CheckFactPlan {
            complexity_paths,
            ..Default::default()
        },
        None,
        Arc::clone(&sources),
    );
    diagnostics_prepared(root, config, files, Some(&facts), &sources, None, false)
        .map(|diagnostics| diagnostics.findings)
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
    let root = normalize_path(root);
    super::file_diagnostics::collect_prepared_applications(
        RULE_ID,
        &root,
        config.rule_applications(RULE_ID),
        sources,
        session,
        defer_suppression,
        |rule| run_application(&root, config, files, facts, sources, rule),
    )
}

fn run_application(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    rule: &RuleDef,
) -> Result<AnalysisDiagnostics> {
    let options = validate_options(rule.try_rule_options()?)?;
    let filter = RulePathFilter::new(root, config, rule)?;
    let mut paths: Vec<_> = files
        .iter()
        .map(|path| normalize_path(path))
        .filter(|path| is_supported_source(path) && filter.is_match(path))
        .collect();
    let selection = Selection::prepare(root, &options.scope, &paths)?;
    paths.retain(|path| selection.includes_file(&relative_slash_path(root, path)));
    let inputs = collect_inputs(
        root,
        &paths,
        options.limits.count_optional_chaining,
        facts,
        sources,
    )?;
    let mut baseline_problem = None;
    let baseline = match options.limits.baseline_file.as_deref() {
        Some(file) => match read_baseline_file(root, RULE_ID, file, sources)
            .and_then(|doc| BaselineIndex::build(RULE_ID, Some(&doc), &options.limits.exceptions))
        {
            Ok(baseline) => baseline,
            Err(error) => {
                baseline_problem = Some(RuleFinding {
                    rule: RULE_ID.to_owned(),
                    file: file.to_owned(),
                    line: 1,
                    message: format!("could not use CRAP baseline: {error:#}"),
                    import: None,
                    target: Some("invalid-baseline".to_owned()),
                    causes: Vec::new(),
                });
                BaselineIndex::build(RULE_ID, None, &options.limits.exceptions)?
            }
        },
        None => BaselineIndex::build(RULE_ID, None, &options.limits.exceptions)?,
    };
    let coverage = load_coverage(root, &options.lcov_files, sources);
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let mut output = evaluate_with_diagnostic_filter(
        EvaluateRequest {
            files: &inputs,
            coverage: &coverage,
            options: &options,
            baseline: &baseline,
            unanalyzable: policy,
            message: rule.message.as_deref(),
            includes: &|function| selection.includes(function),
        },
        |finding| selection.includes_diagnostic(root, sources, finding),
    );
    output.findings.extend(baseline_problem);
    for missing in selection.unmatched_files(root, &paths) {
        output.unanalyzable(policy, RuleFinding {
            rule: RULE_ID.to_owned(),
            file: relative_slash_path(root, &root.join(missing)),
            line: 1,
            message: rule.message.clone().unwrap_or_else(|| {
                "configured scope.paths entry matched no eligible source file; correct the path or include filters".to_owned()
            }),
            import: None,
            target: Some("unanalyzable".to_owned()),
            causes: Vec::new(),
        });
    }
    Ok(output)
}

fn load_coverage(root: &Path, files: &[String], sources: &SourceStore) -> LineCoverage {
    let root_label = root.to_string_lossy();
    let mut coverage = LineCoverage::new(&root_label);
    for file in files {
        let path = root.join(file);
        let Some(path) = sources.validated_regular_path(root, &path) else {
            return LineCoverage::new(&root_label);
        };
        match sources.read_path(&path) {
            Ok(text) => coverage.add_lcov(text.as_bytes()),
            Err(error) => {
                let Some(invalid) = error
                    .get_ref()
                    .and_then(|inner| inner.downcast_ref::<std::string::FromUtf8Error>())
                else {
                    return LineCoverage::new(&root_label);
                };
                coverage.add_lcov(invalid.as_bytes());
            }
        }
    }
    coverage
}
