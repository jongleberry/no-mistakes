use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_enabled;
use no_mistakes_core::codebase::rules::rule_set::{MarkdownCandidates, PreparedMarkdownFacts};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rules_quality::markdown_child_links::RULE_ID as MARKDOWN_CHILD_LINKS;
use no_mistakes_rules_quality::markdown_facts::{MarkdownFactMap, MarkdownFactPlan};
use no_mistakes_rules_quality::markdown_link_display_text::RULE_ID as MARKDOWN_LINK_DISPLAY_TEXT;
use no_mistakes_rules_quality::markdown_mermaid_validation::RULE_ID as MARKDOWN_MERMAID_VALIDATION;
use no_mistakes_rules_quality::markdown_reachability::RULE_ID as MARKDOWN_REACHABILITY;
use no_mistakes_rules_quality::markdown_structure_budget::RULE_ID as MARKDOWN_STRUCTURE_BUDGET;
use std::path::Path;

pub(crate) fn prepare_markdown_facts(
    root: &Path,
    config: &NoMistakesConfig,
    candidates: MarkdownCandidates<'_>,
    sources: &SourceStore,
) -> Result<PreparedMarkdownFacts> {
    let mut plan = MarkdownFactPlan::default();
    if rule_enabled(config, MARKDOWN_LINK_DISPLAY_TEXT) {
        plan.request_display_links(super::link_display_text::fact_candidate_files(
            root,
            config,
            candidates.link_display_text,
        )?);
    }
    if rule_enabled(config, MARKDOWN_MERMAID_VALIDATION) {
        plan.request_pulldown(super::mermaid_validation::fact_candidate_files(
            root,
            config,
            candidates.mermaid_validation,
        )?);
    }
    for (rule_id, files) in [
        (MARKDOWN_CHILD_LINKS, candidates.child_links),
        (MARKDOWN_REACHABILITY, candidates.reachability),
        (MARKDOWN_STRUCTURE_BUDGET, candidates.structure_budget),
    ] {
        if rule_enabled(config, rule_id) {
            plan.request_pulldown(super::scope::markdown_files(files));
        }
    }
    Ok(Box::new(MarkdownFactMap::prepare(&plan, sources)))
}
