use super::allow_audit::DeletedRows;
use super::complexity::{collect_inputs, is_supported_source, is_ts_source, ComplexityDemand};
use super::config_diagnostic::{baseline_rows, config_entries};
use super::path_filter::RulePathFilter;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::baseline::{read_baseline_with, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::file_disabled;
use no_mistakes_rules_quality::crap::{
    evaluate_with_diagnostic_filter, parse_crap_baseline_json, CompiledCrapOptions,
    CrapRuleOptions, CrapScope, EvaluateRequest, LineCoverage,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod body_lines;
mod go_profile;
mod scope;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
use scope::Selection;

pub const RULE_ID: &str = "crap";

pub(super) fn validate_options(options: CrapRuleOptions) -> Result<CompiledCrapOptions> {
    CompiledCrapOptions::compile(options)
}

fn eligible_paths(files: &[PathBuf], filter: &RulePathFilter) -> Vec<PathBuf> {
    files
        .iter()
        .map(|path| normalize_path(path))
        .filter(|path| is_supported_source(path) && filter.is_match(path))
        .collect()
}

pub(super) fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
    demands: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    let root = normalize_path(root);
    for rule in config.rule_applications(RULE_ID) {
        let options = validate_options(rule.try_rule_options()?)?;
        let demand =
            ComplexityDemand::for_optional_chaining(options.limits.count_optional_chaining);
        let filter = RulePathFilter::new(&root, config, rule)?;
        let paths = eligible_paths(files, &filter);
        if !paths.iter().any(|path| is_ts_source(path)) {
            continue;
        }
        let Ok(selection) = Selection::prepare(&root, &options.scope, &paths, session) else {
            continue;
        };
        for path in paths.into_iter().filter(|path| {
            is_ts_source(path) && selection.includes_file(&relative_slash_path(&root, path))
        }) {
            demands.entry(path).or_default().include(demand);
        }
    }
    Ok(())
}

super::quality_metrics::metric_rule!(RULE_ID, run_application);

fn run_application(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    rule: &RuleDef,
) -> Result<AnalysisDiagnostics> {
    let mut options = validate_options(rule.try_rule_options()?)?;
    let limits = &mut options.limits;
    limits.config = config_entries(root, config, sources, rule);
    limits.baseline_rows = baseline_rows(root, limits.baseline_file.as_deref(), sources);
    let filter = RulePathFilter::new(root, config, rule)?;
    let mut paths = eligible_paths(files, &filter);
    let selection = Selection::prepare(root, &options.scope, &paths, session)?;
    paths.retain(|path| selection.includes_file(&relative_slash_path(root, path)));
    let inputs = collect_inputs(
        root,
        &paths,
        options.limits.count_optional_chaining,
        facts,
        sources,
    )?;
    let mut baseline_problem = None;
    let mut saved_rows = Vec::new();
    let baseline = match options.limits.baseline_file.as_deref() {
        Some(file) => {
            match read_baseline_with(root, RULE_ID, file, sources, parse_crap_baseline_json)
                .and_then(|saved| {
                    let index = BaselineIndex::build(
                        RULE_ID,
                        Some(&saved.file),
                        &options.limits.exceptions,
                    )?;
                    options.complexity_ceilings = saved.ceilings;
                    saved_rows = saved.file.entries;
                    Ok(index)
                }) {
                Ok(baseline) => baseline,
                Err(error) => {
                    baseline_problem = Some(RuleFinding {
                        rule: RULE_ID.to_owned(),
                        file: file.to_owned(),
                        line: 1,
                        message: rule
                            .with_message(format!("could not use CRAP baseline: {error:#}")),
                        import: None,
                        target: Some("invalid-baseline".to_owned()),
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    });
                    BaselineIndex::build(RULE_ID, None, &options.limits.exceptions)?
                }
            }
        }
        None => BaselineIndex::build(RULE_ID, None, &options.limits.exceptions)?,
    };
    let resolve_go = go_profile::resolver(root, &paths, sources);
    let mut coverage = LineCoverage::from_lcov_inputs(
        &no_mistakes_invocation::RepoPath::slash_os_display(root),
        options
            .lcov_files
            .iter()
            .map(|file| read_lcov(root, file, sources, &resolve_go)),
    );
    body_lines::register(&mut coverage, root, &paths, sources);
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
        |file| file_disabled(root, file, RULE_ID, sources),
    );
    output.findings.extend(baseline_problem);
    // The other scopes speak only for the files or lines they select.
    if matches!(options.scope, CrapScope::Project) {
        if let Some(deleted) = DeletedRows::new(root, config, rule, sources, session) {
            output.findings.extend(deleted.findings(
                options.limits.baseline_file.as_deref(),
                &[("entries", &saved_rows)],
                &options.limits.exceptions,
            ));
        }
    }
    for (missing, index) in selection.unmatched_files(root, &paths) {
        let missing = relative_slash_path(root, &crate::config::resolve(root, missing));
        let problem = format!("configured scope.paths entry `{missing}` matched no eligible source file; correct the path or include filters");
        let message = rule.with_message(problem);
        let target = "unanalyzable".to_owned();
        let entry = ("scope.paths", index);
        output.unanalyzable(
            policy,
            options
                .limits
                .config
                .finding(RULE_ID, entry, message, target),
        );
    }
    Ok(output)
}

/// Invalid UTF-8 is tolerated (the parser reports it); any other read failure is `None`.
fn read_lcov(
    root: &Path,
    file: &str,
    sources: &SourceStore,
    resolve_go: impl Fn(&str) -> Option<String>,
) -> Option<Vec<u8>> {
    let path =
        sources.validated_regular_path(root, &crate::config::resolve(root, Path::new(file)))?;
    match sources.read_path(&path) {
        Ok(text) => no_mistakes_rules_quality::crap::profiles::as_lcov(&text, resolve_go),
        Err(error) => error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<std::string::FromUtf8Error>())
            .map(|invalid| invalid.as_bytes().to_vec()),
    }
}
