use super::allow_audit::ExceptionAudit;
use super::complexity::{is_ts_source, ComplexityDemand};
use super::path_filter::RulePathFilter;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_metrics::duplication::DuplicationSource;
use no_mistakes_rule_kernel::baseline::{
    read_baseline_file, BaselineEntry, BaselineIndex, BaselineSource, IndexedBaselineEntry,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use no_mistakes_rules_quality::duplication::{
    clone_files, evaluate_audited, CompiledDuplicationOptions,
};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod bash_tokens;
mod generated;
mod languages;
mod prepare;
mod python_tokens;
use prepare::{prepare_file, Input, Pass, PreparedFile};
mod rust_tokens;
mod suppression;
mod tree_sitter_parser;
mod tree_sitter_tokens;
pub(crate) use languages::DuplicationLanguage;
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

super::quality_metrics::metric_rule!(RULE_ID, evaluate_application, Pass::new);

fn evaluate_application(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    pass: &Pass<'_>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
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
    let saved = baseline_doc.map_or_else(Vec::new, |doc| doc.entries);
    let audit_rows = |option, rows: &[BaselineEntry]| {
        let entries = rows.iter().map(|row| {
            (
                format!("{}#{}", row.file, row.symbol),
                clone_files(&row.file, &row.symbol),
            )
        });
        ExceptionAudit::new_files(root, config, rule, sources, option, entries)
    };
    let inline = audit_rows("exceptions", &options.exceptions);
    let mut committed = audit_rows("baselineFile", &saved);
    if let Some(file) = options.baseline_file.as_deref() {
        committed = committed.in_baseline(root, file, sources);
    }
    let used = |used: &IndexedBaselineEntry| {
        let (audit, rows) = match used.source {
            BaselineSource::File => (&committed, &saved),
            BaselineSource::Inline => (&inline, &options.exceptions),
        };
        audit
            .audit
            .usage
            .suppress(rows.iter().map(|row| row == &used.entry));
    };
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
        .map(|path| prepare_file(root, path, pass, sources, options.include_generated))
        .collect();

    let mut output = AnalysisDiagnostics::default();
    let mut by_language: BTreeMap<DuplicationLanguage, Vec<Input<'_>>> = BTreeMap::new();
    for (path, item) in selected.iter().zip(prepared) {
        match item {
            PreparedFile::Ready(language, input) => {
                inline.checked(path);
                committed.checked(path);
                by_language.entry(language).or_default().push(input);
            }
            PreparedFile::Unanalyzable(path, reason) => {
                let mut finding = unanalyzable_source(root, &path, RULE_ID, reason);
                finding.message = rule.with_message(finding.message);
                output.unanalyzable(policy, finding);
            }
            PreparedFile::Generated => {
                inline.checked(path);
                committed.checked(path);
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
        let evaluated = evaluate_audited(&views, &options, &baseline, message, Some(&used));
        output
            .findings
            .extend(evaluated.active.into_iter().map(|(finding, _)| finding));
        output
            .suppressed
            .extend(suppression::collect(inputs, evaluated.before_suppression));
    }
    // Clones are never looked for outside `include`, so a committed row is judged within it.
    // Inline exceptions keep the wider scope of the other exception lists.
    for (audit, within_include) in [(&inline, false), (&committed, true)] {
        output.findings.extend(audit.finish_application(
            root,
            config,
            rule,
            sources,
            session,
            |path| {
                DuplicationLanguage::from_path(path).is_some()
                    && (!within_include || filter.is_match(path))
            },
        )?);
    }
    sort_findings(&mut output.findings);
    output.suppressed.sort();
    output.suppressed.dedup();
    Ok(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
