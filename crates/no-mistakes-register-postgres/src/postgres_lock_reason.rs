use super::{PreparedRuleContext, RuleFinding};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::QueryApplication;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, SqlFactContext};
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use options::{resolve_unanalyzable, CompiledOptions};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use no_mistakes_postgres_rules::lock_reason::findings;
#[cfg(test)]
mod configuration_tests;
mod options;

mod followed;
mod ratchet;
mod rust;
mod scan;
#[cfg(test)]
mod tests;

pub use no_mistakes_postgres_rules::lock_reason::RULE_ID;

pub(crate) fn collect_application_errors(
    _root: &Path,
    config: &NoMistakesConfig,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
) -> Result<BTreeSet<String>> {
    let opts = rule.strict_rule_options()?;
    let mut app_errors = BTreeSet::new();
    if let Err(error) = CompiledOptions::from_options(opts) {
        app_errors.insert(format!("{error:#}"));
    }
    if let Err(error) = resolve_unanalyzable(config, rule) {
        app_errors.insert(format!("{error:#}"));
    }
    Ok(app_errors)
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_source_store(root, config, files, |root, config, files, sources| {
        Ok(
            diagnostics_with_files_sources_and_facts(root, config, files, sources, None, false)?
                .findings,
        )
    })
}

#[doc(hidden)]
pub fn diagnostics_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    facts: Option<&CheckFactMap>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let owned_facts;
    let facts = match facts {
        Some(prepared) => prepared,
        None => {
            owned_facts = no_mistakes_core::codebase::rules::prepare_sql_rule_facts(
                root, config, files, sources, RULE_ID,
            )?;
            &owned_facts
        }
    };
    let context = PreparedRuleContext::new(root, config, files, sources, facts);
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut placed = Vec::new();
    for (index, rule) in config.rule_applications(RULE_ID).into_iter().enumerate() {
        let options = CompiledOptions::from_rule(rule)?;
        let policy = resolve_unanalyzable(config, rule)?;
        let mut selected =
            super::selected_rule_files_with_sources(root, config, rule, files, sources)?;
        selected.retain(|path| options.paths.includes(&relative_slash_path(root, path)));
        selected.sort_unstable();
        selected.dedup();
        let view = facts.for_sql_application(index, rule.name.as_deref());
        let fact_ctx = view
            .as_ref()
            .map_or(facts as &dyn SqlFactContext, |view| view);
        let mut out = scan::collect(root, &options, &selected, sources, fact_ctx)?;
        if rule.delegate_sql_gaps {
            out.unanalyzable.clear();
        } else if policy != no_mistakes_core::config::v2::Unanalyzable::Ignore {
            let application = QueryApplication::direct(config, rule, index, policy);
            for (span, position, reason) in out.query_gaps.drain(..) {
                facts.record_query_gap(
                    &mut out.unanalyzable[position],
                    span,
                    reason,
                    &application,
                    String::new(),
                );
            }
        }
        out.unanalyzable.append(&mut out.rule_local_gaps);
        let mut ratchet = ratchet::apply(
            root,
            config,
            sources,
            rule,
            options.max_unmarked,
            &mut out,
            &mut diagnostics,
        );
        out.settle();
        if let Some(prefix) = &rule.message {
            for finding in out
                .findings
                .iter_mut()
                .chain(out.unanalyzable.iter_mut())
                .chain(out.placed.iter_mut().map(|(_, finding)| finding))
                .chain(ratchet.iter_mut())
            {
                finding.message = with_message(Some(prefix), std::mem::take(&mut finding.message));
            }
        }
        if !defer_suppression {
            no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
                root,
                &mut out.findings,
                sources,
            );
            no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
                root,
                &mut out.unanalyzable,
                sources,
            );
            out.placed.retain(|(_, finding)| {
                let mut kept = vec![finding.clone()];
                no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
                    root, &mut kept, sources,
                );
                !kept.is_empty()
            });
        }
        placed.append(&mut out.placed);
        diagnostics.findings.extend(out.findings);
        diagnostics.advisories.extend(ratchet);
        for finding in out.unanalyzable {
            diagnostics.unanalyzable(policy, finding);
        }
    }
    let unmatched = crate::postgres_unmatched_executors::check(
        root,
        config,
        RULE_ID,
        files,
        sources,
        Some(context.facts),
    )?;
    diagnostics.findings.extend(unmatched);
    super::sort_findings(&mut diagnostics.findings);
    diagnostics.findings.dedup();
    place(&mut diagnostics.findings, placed);
    super::sort_findings(&mut diagnostics.advisories);
    diagnostics.advisories.dedup();
    Ok(diagnostics)
}

/// Add the findings of locks in inserted text. Two of them read alike, so only
/// two readings of one place are one finding.
fn place(findings: &mut Vec<RuleFinding>, mut placed: Vec<((usize, usize), RuleFinding)>) {
    let mut seen = std::collections::HashSet::new();
    placed.retain(|(place, finding)| {
        seen.insert((
            *place,
            finding.file.clone(),
            finding.line,
            finding.message.clone(),
        ))
    });
    findings.extend(placed.into_iter().map(|(_, finding)| finding));
    // `sort_findings` would merge the places again.
    findings.sort();
}
