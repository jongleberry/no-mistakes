use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::allow_audit::ExceptionAudit;
use no_mistakes_core::codebase::rules::duplication::{
    prepare::{prepare_file, Input, Pass, PreparedFile},
    suppression, DuplicationLanguage, RULE_ID,
};
use no_mistakes_core::codebase::rules::file_diagnostics::collect_prepared_applications;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_metrics::duplication::DuplicationSource;
use no_mistakes_rule_kernel::baseline::{
    read_baseline_file, BaselineEntry, BaselineIndex, BaselineSource, IndexedBaselineEntry,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use no_mistakes_rules_quality::duplication::{
    clone_files, evaluate_audited_with_covered, CompiledDuplicationOptions,
};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod test_overlap;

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
    let pass = Pass::new(facts);
    collect_prepared_applications(
        RULE_ID,
        &root,
        config.rule_applications(RULE_ID),
        sources,
        session,
        defer_suppression,
        |rule| evaluate_application(&root, config, files, &pass, sources, session, rule),
    )
}

pub(crate) fn evaluate_application(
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
    let covered_index = session
        .and_then(|session| session.duplicate_body_exact_groups(config))
        .and_then(test_overlap::CoveredTestIndex::new);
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
        let tokens_by_file: FxHashMap<&str, &[no_mistakes_metrics::duplication::SourceToken]> =
            covered_index.as_ref().map_or_else(FxHashMap::default, |_| {
                inputs
                    .iter()
                    .map(|input| (input.file.as_str(), input.tokens.as_slice()))
                    .collect()
            });
        let covers = |spans: &[no_mistakes_metrics::duplication::CloneSpan]| {
            covered_index
                .as_ref()
                .is_some_and(|index| index.covers(spans, &tokens_by_file))
        };
        let evaluated = evaluate_audited_with_covered(
            &views,
            &options,
            &baseline,
            message,
            Some(&used),
            covered_index
                .as_ref()
                .map(|_| &covers as no_mistakes_rules_quality::duplication::Covered<'_>),
        );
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
