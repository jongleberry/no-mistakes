use super::complexity::{is_ts_source, ComplexityDemand};
use super::path_filter::RulePathFilter;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap, CheckFactPlan,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{
    disable_directives, relative_slash_path, DisableDirective, SourceStore,
};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_metrics::duplication::{DuplicationSource, SourceToken};
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use no_mistakes_rules_quality::duplication::{evaluate, CompiledDuplicationOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "duplication";

pub(super) fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    demands: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    for rule in config.rule_applications(RULE_ID) {
        let filter = RulePathFilter::new(root, config, rule)?;
        for file in files
            .iter()
            .filter(|path| is_ts_source(path) && filter.is_match(path))
        {
            demands.entry(normalize_path(file)).or_default().duplication = true;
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
        |rule| evaluate_application(&root, config, files, facts, sources, rule),
    )
}

struct Input<'a> {
    file: String,
    tokens: &'a [SourceToken],
    suppressed: Vec<(u32, u32)>,
}

fn evaluate_application(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    rule: &RuleDef,
) -> Result<AnalysisDiagnostics> {
    let filter = RulePathFilter::new(root, config, rule)?;
    let options = CompiledDuplicationOptions::compile(rule.try_rule_options()?)?;
    let baseline_doc = options
        .baseline_file
        .as_deref()
        .map(|file| read_baseline_file(root, RULE_ID, file, sources))
        .transpose()?;
    let baseline = BaselineIndex::build(RULE_ID, baseline_doc.as_ref(), &options.exceptions)?;
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let mut output = AnalysisDiagnostics::default();
    let mut inputs = Vec::new();
    let selected = files
        .iter()
        .map(|path| normalize_path(path))
        .filter(|path| is_ts_source(path) && filter.is_match(path))
        .collect::<BTreeSet<_>>();
    for path in selected {
        let suppressed = sources
            .read_source_path(&path)
            .map(|source| suppressed_lines(&source))
            .unwrap_or_default();
        if suppressed.as_slice() == [(1, u32::MAX)] {
            continue;
        }
        let Some(tokens) = facts
            .and_then(|facts| facts.ts.get(&path))
            .and_then(|facts| facts.complexity.duplication.as_deref())
        else {
            output.unanalyzable(
                policy,
                unanalyzable_source(root, &path, RULE_ID, "prepared tokens are unavailable"),
            );
            continue;
        };
        inputs.push(Input {
            file: relative_slash_path(root, &path),
            tokens,
            suppressed,
        });
    }
    let views = inputs
        .iter()
        .map(|input| DuplicationSource {
            file: &input.file,
            tokens: input.tokens,
            suppressed: &input.suppressed,
        })
        .collect::<Vec<_>>();
    output.findings.extend(evaluate(
        &views,
        &options,
        &baseline,
        rule.message.as_deref(),
    ));
    Ok(output)
}

fn suppressed_lines(source: &str) -> Vec<(u32, u32)> {
    let mut ranges = Vec::new();
    for item in disable_directives(source, true)
        .into_iter()
        .filter(|item| item.rule == RULE_ID)
    {
        let line = match item.directive {
            DisableDirective::File { .. } => return vec![(1, u32::MAX)],
            DisableDirective::Line { line } => line,
            DisableDirective::NextLine { line } => line.saturating_add(1),
        };
        ranges.push((line, line));
    }
    ranges
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
