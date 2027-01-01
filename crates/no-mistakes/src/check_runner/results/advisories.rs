use anyhow::Result;
#[doc(hidden)]
pub mod sql;
pub(super) use sql::merge_sql;
mod severity;
#[cfg(not(feature = "test-support"))]
pub(super) use severity::demote;
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub use severity::demote;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(super) fn merge_sql_unprefixed(
    advisories: &mut Vec<no_mistakes::codebase::rules::RuleFinding>,
    root: &std::path::Path,
    sources: &no_mistakes::codebase::ts_source::SourceStore,
    facts: &no_mistakes::codebase::check_facts::CheckFactMap,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    verdicts: &[no_mistakes::codebase::postgres::SqlObligationVerdict],
    baselines: Option<&mut no_mistakes::check_ratchet::advisories::SqlFingerprints>,
) -> std::collections::BTreeSet<(String, String, usize, String)> {
    merge_sql(
        advisories, root, sources, facts, config, verdicts, baselines,
    );
    advisories
        .iter()
        .filter(|f| {
            no_mistakes::codebase::rules::entry_messages::applies_entry_message_itself(&f.rule)
        })
        .map(|f| (f.rule.clone(), f.file.clone(), f.line, f.message.clone()))
        .collect()
}

pub(super) fn take_from(
    completed: &mut super::CompletedDomainChecks,
) -> Vec<no_mistakes::codebase::rules::RuleFinding> {
    let mut out = std::mem::take(&mut completed.queues.advisories);
    out.extend(std::mem::take(&mut completed.rules.advisories));
    out.extend(std::mem::take(&mut completed.filesystem_rules.advisories));
    out
}

pub(super) fn collect(
    enabled: bool,
    include_suppressed: bool,
    root: &std::path::Path,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    files: &[std::path::PathBuf],
    sources: &no_mistakes::codebase::ts_source::SourceStore,
) -> Result<Vec<no_mistakes::codebase::rules::RuleFinding>> {
    if !enabled {
        return Ok(Vec::new());
    }
    let mut advisories = if include_suppressed {
        no_mistakes::codebase::rules::agents_md_max_size::advisories_with_files_sources_and_deferred_suppression(root, config, files, sources)?
    } else {
        no_mistakes::codebase::rules::agents_md_max_size::advisories_with_files_and_sources(
            root, config, files, sources,
        )?
    };
    advisories.sort();
    advisories.dedup();
    Ok(advisories)
}
