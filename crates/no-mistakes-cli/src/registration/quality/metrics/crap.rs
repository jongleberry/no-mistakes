use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::allow_audit::DeletedRows;
use no_mistakes_core::codebase::rules::complexity::{
    collect_inputs, is_supported_source, is_ts_js_source, ComplexityDemand,
};
use no_mistakes_core::codebase::rules::config_diagnostic::config_entries;
use no_mistakes_core::codebase::rules::file_diagnostics::collect_prepared_applications;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::suppression::file_disabled;
use no_mistakes_rules_quality::complexity::FileComplexityInput;
use no_mistakes_rules_quality::crap::{
    evaluate_with_diagnostic_filter, CompiledCrapOptions, CrapRuleOptions, CrapScope,
    EvaluateRequest, LineCoverage,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod baseline;
mod body_lines;
mod go_profile;
pub(crate) mod scope;
use scope::Selection;

pub(crate) const RULE_ID: &str = "crap";

pub(crate) fn validate_options(options: CrapRuleOptions) -> Result<CompiledCrapOptions> {
    CompiledCrapOptions::compile(options)
}

fn eligible_paths(files: &[PathBuf], filter: &RulePathFilter) -> Vec<PathBuf> {
    files
        .iter()
        .map(|path| normalize_path(path))
        .filter(|path| is_supported_source(path) && filter.is_match(path))
        .collect()
}

pub(crate) fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
    demands: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    let root = normalize_path(root);
    for rule in config.rule_applications(RULE_ID) {
        let options = validate_options(rule.try_rule_options()?)?;
        let mut demand =
            ComplexityDemand::for_optional_chaining(options.limits.count_optional_chaining);
        demand.structural_lines = !options.lcov_providers.is_empty();
        let filter = RulePathFilter::new(&root, config, rule)?;
        let paths = eligible_paths(files, &filter);
        if !paths.iter().any(|path| is_ts_js_source(path)) {
            continue;
        }
        let Ok(selection) = Selection::prepare(&root, &options.scope, &paths, session) else {
            continue;
        };
        for path in paths.into_iter().filter(|path| {
            is_ts_js_source(path) && selection.includes_file(&relative_slash_path(&root, path))
        }) {
            demands.entry(path).or_default().include(demand);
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
    let root = normalize_path(root);
    collect_prepared_applications(
        RULE_ID,
        &root,
        config.rule_applications(RULE_ID),
        sources,
        session,
        defer_suppression,
        |rule| run_application(&root, config, files, facts, sources, session, rule),
    )
}

pub(crate) fn run_application(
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
    limits.baseline_rows = super::baseline_rows(root, limits.baseline_file.as_deref(), sources);
    let filter = RulePathFilter::new(root, config, rule)?;
    let reports = crate::registration::lcov::Reports::new(
        root,
        facts,
        RULE_ID,
        &options.lcov_providers,
        options
            .lcov_files
            .iter()
            .filter(|name| {
                sources
                    .validated_regular_path(
                        root,
                        &no_mistakes_core::config::resolve(root, Path::new(name)),
                    )
                    .is_some()
            })
            .map(String::as_str),
    )?;
    let mut coverage = go_profile::load(root, files, sources, &options.lcov_files, &reports);
    let mut paths = eligible_paths(files, &filter);
    let selection = Selection::prepare(root, &options.scope, &paths, session)?;
    paths.retain(|path| selection.includes_file(&relative_slash_path(root, path)));
    let inputs: Vec<FileComplexityInput> = collect_inputs(
        root,
        &paths,
        options.limits.count_optional_chaining,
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
    let loaded = baseline::load(root, sources, rule, &mut options)?;
    body_lines::register(&mut coverage, root, &paths, sources);
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let mut output = evaluate_with_diagnostic_filter(
        EvaluateRequest {
            files: &inputs,
            coverage: &coverage,
            options: &options,
            baseline: &loaded.index,
            unanalyzable: policy,
            message: rule.message.as_deref(),
            includes: &|function| selection.includes(function),
        },
        |finding| selection.includes_diagnostic(root, sources, finding),
        |file| file_disabled(root, file, RULE_ID, sources),
    );
    output.findings.extend(loaded.problem);
    if matches!(options.scope, CrapScope::Project) {
        if let Some(deleted) = DeletedRows::new(root, config, rule, sources, session) {
            output.findings.extend(deleted.findings(
                options.limits.baseline_file.as_deref(),
                &[("entries", &loaded.saved_rows)],
                &options.limits.exceptions,
            ));
        }
    }
    for (missing, index) in selection.unmatched_files(root, &paths) {
        let missing = relative_slash_path(root, &no_mistakes_core::config::resolve(root, missing));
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
