use super::complexity::{is_ts_source, ComplexityDemand};
use super::path_filter::RulePathFilter;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_metrics::duplication::{DuplicationSource, SourceToken};
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BaselineIndex};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use no_mistakes_rules_quality::duplication::{evaluate, CompiledDuplicationOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod suppression;
use suppression::DirectiveRanges;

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

super::quality_metrics::metric_rule!(RULE_ID, evaluate_application);

struct Input<'a> {
    file: String,
    tokens: &'a [SourceToken],
    suppressed: DirectiveRanges,
}

fn evaluate_application(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    _session: Option<&AnalysisSession>,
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
            .map(|source| DirectiveRanges::from_source(&source))
            .unwrap_or_default();
        let Some(tokens) = facts
            .and_then(|facts| facts.ts.get(&path))
            .and_then(|facts| facts.complexity.duplication.as_deref())
        else {
            if !suppressed.covers_file() {
                output.unanalyzable(
                    policy,
                    unanalyzable_source(root, &path, RULE_ID, "prepared tokens are unavailable"),
                );
            }
            continue;
        };
        let file = relative_slash_path(root, &path);
        inputs.push(Input {
            file,
            tokens,
            suppressed,
        });
    }
    let views = inputs
        .iter()
        .map(|input| DuplicationSource {
            file: &input.file,
            tokens: input.tokens,
            suppressed: input.suppressed.ranges(),
        })
        .collect::<Vec<_>>();
    let message = rule.message.as_deref();
    let evaluated = evaluate(&views, &options, &baseline, message);
    let mut findings = evaluated
        .active
        .into_iter()
        .map(|(finding, _)| finding)
        .collect();
    sort_findings(&mut findings);
    output.findings.extend(findings);
    output.suppressed = suppression::collect(&inputs, evaluated.before_suppression);
    Ok(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
