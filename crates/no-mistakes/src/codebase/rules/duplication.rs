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
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod bash_tokens;
mod languages;
mod rust_tokens;
mod suppression;
mod tree_sitter_parser;
mod tree_sitter_tokens;
pub(crate) use languages::DuplicationLanguage;
use suppression::DirectiveRanges;
pub(crate) use tree_sitter_tokens::collect_tree_sitter_tokens;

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

enum TokenSlice<'a> {
    Borrowed(&'a [SourceToken]),
    Owned(Arc<[SourceToken]>),
}

impl TokenSlice<'_> {
    fn as_slice(&self) -> &[SourceToken] {
        match self {
            Self::Borrowed(tokens) => tokens,
            Self::Owned(tokens) => tokens,
        }
    }
}

struct Input<'a> {
    file: String,
    tokens: TokenSlice<'a>,
    suppressed: DirectiveRanges,
}

enum PreparedFile<'a> {
    Ready(DuplicationLanguage, Input<'a>),
    Unanalyzable(PathBuf, String),
    Skipped,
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
    let selected = files
        .iter()
        .map(|path| normalize_path(path))
        .filter(|path| DuplicationLanguage::from_path(path).is_some() && filter.is_match(path))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();

    let prepared: Vec<PreparedFile<'_>> = selected
        .par_iter()
        .map(|path| prepare_file(root, path, facts, sources))
        .collect();

    let mut output = AnalysisDiagnostics::default();
    let mut by_language: BTreeMap<DuplicationLanguage, Vec<Input<'_>>> = BTreeMap::new();
    for item in prepared {
        match item {
            PreparedFile::Ready(language, input) => {
                by_language.entry(language).or_default().push(input);
            }
            PreparedFile::Unanalyzable(path, reason) => {
                output.unanalyzable(policy, unanalyzable_source(root, &path, RULE_ID, reason));
            }
            PreparedFile::Skipped => {}
        }
    }

    let message = rule.message.as_deref();
    for inputs in by_language.values() {
        let views = inputs
            .iter()
            .map(|input| DuplicationSource {
                file: &input.file,
                tokens: input.tokens.as_slice(),
                suppressed: input.suppressed.ranges(),
            })
            .collect::<Vec<_>>();
        let evaluated = evaluate(&views, &options, &baseline, message);
        output
            .findings
            .extend(evaluated.active.into_iter().map(|(finding, _)| finding));
        output
            .suppressed
            .extend(suppression::collect(inputs, evaluated.before_suppression));
    }
    sort_findings(&mut output.findings);
    output.suppressed.sort();
    output.suppressed.dedup();
    Ok(output)
}

fn prepare_file<'a>(
    root: &Path,
    path: &Path,
    facts: Option<&'a CheckFactMap>,
    sources: &SourceStore,
) -> PreparedFile<'a> {
    let Some(language) = DuplicationLanguage::from_path(path) else {
        return PreparedFile::Skipped;
    };
    let suppressed = sources
        .read_source_path(path)
        .map(|source| DirectiveRanges::from_source_for_path(&source, path))
        .unwrap_or_default();
    let tokens = match language {
        DuplicationLanguage::JsTs => match facts
            .and_then(|facts| facts.ts.get(path))
            .and_then(|facts| facts.complexity.duplication.as_deref())
        {
            Some(tokens) => Ok(TokenSlice::Borrowed(tokens)),
            None => Err("prepared tokens are unavailable".to_owned()),
        },
        _ => sources
            .duplication_tokens(path, language)
            .map(TokenSlice::Owned),
    };
    match tokens {
        Ok(tokens) => PreparedFile::Ready(
            language,
            Input {
                file: relative_slash_path(root, path),
                tokens,
                suppressed,
            },
        ),
        Err(reason) => {
            if suppressed.covers_file() {
                PreparedFile::Skipped
            } else {
                PreparedFile::Unanalyzable(path.to_path_buf(), reason)
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
