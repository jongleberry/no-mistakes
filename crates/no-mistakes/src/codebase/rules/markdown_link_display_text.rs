use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::markdown_link_display_text::{
    effective_extensions, scan_with_facts,
};
pub use no_mistakes_rules_quality::markdown_link_display_text::{Options, RULE_ID};
use std::path::{Path, PathBuf};

pub(crate) fn fact_candidate_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let extensions: Result<Vec<Vec<String>>> = config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            Ok(effective_extensions(&opts)
                .into_iter()
                .map(str::to_owned)
                .collect())
        })
        .collect();
    let mut extensions = extensions?.into_iter().flatten().collect::<Vec<_>>();
    extensions.sort();
    extensions.dedup();
    Ok(files
        .iter()
        .filter(|path| {
            let rel = relative_slash_path(root, path);
            extensions.iter().any(|extension| rel.ends_with(extension))
        })
        .cloned()
        .collect())
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut plan = super::markdown_facts::MarkdownFactPlan::default();
    plan.request_display_links(fact_candidate_files(root, config, all_files)?);
    let facts = super::markdown_facts::MarkdownFactMap::prepare(&plan, sources);
    check_with_files_sources_and_facts(root, config, all_files, &facts)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    facts: &super::markdown_facts::MarkdownFactMap,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|p| super::file_allowed_by_roots_and_skip(root, &skip, p, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        scan_with_facts(root, &opts, &files, facts)
    })
}
