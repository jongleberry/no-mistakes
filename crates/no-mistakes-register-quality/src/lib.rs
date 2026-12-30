pub mod csharp;
pub mod docs;
pub mod markdown;
pub mod metrics;
pub mod package_config;
pub mod path_layout;
pub mod rust_manifest;
pub mod swift;
pub mod ts_graph;

#[cfg(test)]
mod tests;

use no_mistakes_core::codebase::rules::rule_set::QualityRules;

pub static RULES: QualityRules = QualityRules {
    csharp: &csharp::RULES,
    docs: &docs::RULES,
    metrics: &metrics::RULES,
    package_config: &package_config::RULES,
    path_layout: &path_layout::RULES,
    rust_manifest: &rust_manifest::RULES,
    swift: &swift::RULES,
    ts_graph: &ts_graph::RULES,
    validate_agents_md_max_size: markdown::validate_agents_md_max_size,
    validate_markdown_child_links: markdown::validate_markdown_child_links,
    validate_markdown_eval_tests: markdown::validate_markdown_eval_tests,
    validate_markdown_link_display_text: markdown::validate_markdown_link_display_text,
    validate_markdown_reachability: markdown::validate_markdown_reachability,
    validate_markdown_structure_budget: markdown::validate_markdown_structure_budget,
    agents_md_check: markdown::agents_md_max_size::check,
    agents_md_check_prepared: markdown::agents_md_max_size::check_prepared,
    agents_md_advisories_prepared: markdown::agents_md_max_size::advisories_prepared,
    markdown_eval_tests_prepared: markdown::eval_tests::check_with_files_and_sources,
    markdown_link_display_text_prepared: markdown::link_display_text::check_with_files_and_sources,
    markdown_mermaid_validation_check: markdown::mermaid_validation::check_with_files,
    prepare_markdown_facts: markdown::dispatch::prepare_markdown_facts,
    run_markdown_child_links: markdown::child_links::check_with_files_sources_and_facts,
    run_markdown_link_display_text: markdown::link_display_text::check_with_files_sources_and_facts,
    run_markdown_mermaid_validation: markdown::mermaid_validation::check_with_files_and_facts,
    run_markdown_reachability: markdown::reachability::check_with_files_sources_and_facts,
    run_markdown_structure_budget: markdown::structure_budget::check_with_files_sources_and_facts,
};
