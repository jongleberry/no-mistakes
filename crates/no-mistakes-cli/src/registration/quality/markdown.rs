pub(crate) mod agents_md_max_size;
pub(crate) mod child_links;
pub(crate) mod dispatch;
pub(crate) mod eval_tests;
pub(crate) mod link_display_text;
pub(crate) mod mermaid_validation;
pub(crate) mod reachability;
pub(crate) mod scope;
pub(crate) mod structure_budget;

use anyhow::Result;
use no_mistakes_core::config::v2::schema::RuleDef;

pub(super) fn validate_agents_md_max_size(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<agents_md_max_size::Options>()
        .map(drop)
}

pub(super) fn validate_markdown_child_links(rule: &RuleDef) -> Result<()> {
    no_mistakes_rules_quality::markdown_child_links::compile_groups(&rule.strict_rule_options()?)
        .map(drop)
}

pub(super) fn validate_markdown_eval_tests(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<no_mistakes_rules_quality::markdown_eval_tests::Options>()
        .map(drop)
}

pub(super) fn validate_markdown_link_display_text(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<no_mistakes_rules_quality::markdown_link_display_text::Options>()
        .map(drop)
}

pub(super) fn validate_markdown_reachability(rule: &RuleDef) -> Result<()> {
    no_mistakes_rules_quality::markdown_reachability::validate_options(&rule.strict_rule_options()?)
        .map(drop)
}

pub(super) fn validate_markdown_structure_budget(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<no_mistakes_rules_quality::markdown_structure_budget::Options>()
        .map(drop)
}
