use super::{
    candidate_index::RuleCandidateIndex, rule_enabled, RuleFinding, MARKDOWN_CHILD_LINKS,
    MARKDOWN_LINK_DISPLAY_TEXT, MARKDOWN_MERMAID_VALIDATION, MARKDOWN_REACHABILITY,
    MARKDOWN_STRUCTURE_BUDGET,
};
use crate::codebase::rules::rule_set;
use anyhow::Result;
use std::any::Any;
use std::path::Path;
use std::sync::Mutex;

type RuleResults = Mutex<Vec<(&'static str, Result<Vec<RuleFinding>>)>>;

pub(super) fn prepare(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    candidates: &RuleCandidateIndex,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Option<rule_set::PreparedMarkdownFacts>> {
    let any_enabled = [
        MARKDOWN_CHILD_LINKS,
        MARKDOWN_LINK_DISPLAY_TEXT,
        MARKDOWN_MERMAID_VALIDATION,
        MARKDOWN_REACHABILITY,
        MARKDOWN_STRUCTURE_BUDGET,
    ]
    .into_iter()
    .any(|rule_id| rule_enabled(config, rule_id));
    if !any_enabled {
        return Ok(None);
    }
    let facts = (rule_set::quality().prepare_markdown_facts)(
        root,
        config,
        rule_set::MarkdownCandidates {
            child_links: candidates.candidates(MARKDOWN_CHILD_LINKS),
            link_display_text: candidates.candidates(MARKDOWN_LINK_DISPLAY_TEXT),
            mermaid_validation: candidates.candidates(MARKDOWN_MERMAID_VALIDATION),
            reachability: candidates.candidates(MARKDOWN_REACHABILITY),
            structure_budget: candidates.candidates(MARKDOWN_STRUCTURE_BUDGET),
        },
        sources,
    )?;
    Ok(Some(facts))
}

pub(super) fn spawn<'scope>(
    scope: &rayon::Scope<'scope>,
    root: &'scope Path,
    config: &'scope crate::config::v2::NoMistakesConfig,
    candidates: &'scope RuleCandidateIndex,
    facts: Option<&'scope (dyn Any + Send + Sync)>,
    sources: &'scope crate::codebase::ts_source::SourceStore,
    results: &'scope RuleResults,
) {
    let Some(facts) = facts else {
        return;
    };
    let quality = rule_set::quality();
    spawn_rule(
        scope,
        config,
        MARKDOWN_CHILD_LINKS,
        sources,
        results,
        || {
            (quality.run_markdown_child_links)(
                root,
                config,
                candidates.candidates(MARKDOWN_CHILD_LINKS),
                facts,
            )
        },
    );
    spawn_rule(
        scope,
        config,
        MARKDOWN_LINK_DISPLAY_TEXT,
        sources,
        results,
        || {
            (quality.run_markdown_link_display_text)(
                root,
                config,
                candidates.candidates(MARKDOWN_LINK_DISPLAY_TEXT),
                facts,
            )
        },
    );
    spawn_rule(
        scope,
        config,
        MARKDOWN_MERMAID_VALIDATION,
        sources,
        results,
        || {
            (quality.run_markdown_mermaid_validation)(
                root,
                config,
                candidates.candidates(MARKDOWN_MERMAID_VALIDATION),
                facts,
            )
        },
    );
    spawn_rule(
        scope,
        config,
        MARKDOWN_REACHABILITY,
        sources,
        results,
        || {
            (quality.run_markdown_reachability)(
                root,
                config,
                candidates.candidates(MARKDOWN_REACHABILITY),
                facts,
                sources,
            )
        },
    );
    spawn_rule(
        scope,
        config,
        MARKDOWN_STRUCTURE_BUDGET,
        sources,
        results,
        || {
            (quality.run_markdown_structure_budget)(
                root,
                config,
                candidates.candidates(MARKDOWN_STRUCTURE_BUDGET),
                facts,
                sources,
            )
        },
    );
}

fn spawn_rule<'scope>(
    scope: &rayon::Scope<'scope>,
    config: &crate::config::v2::NoMistakesConfig,
    rule_id: &'static str,
    sources: &'scope crate::codebase::ts_source::SourceStore,
    results: &'scope RuleResults,
    run: impl FnOnce() -> Result<Vec<RuleFinding>> + Send + 'scope,
) {
    if rule_enabled(config, rule_id) {
        scope.spawn(move |_| {
            let result = super::execute::trace_rule(sources, rule_id, run);
            results
                .lock()
                .expect("mutex poisoned")
                .push((rule_id, result));
        });
    }
}
