use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    file_allowed_by_roots_and_skip, path_filter, selected_files, skip_dir_set, target_roots,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::markdown_facts::{MarkdownFactMap, MarkdownFactPlan};
use no_mistakes_rules_quality::markdown_link_display_text::{
    effective_extensions, scan_with_facts, Options, RULE_ID,
};
use std::any::Any;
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
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut plan = MarkdownFactPlan::default();
    plan.request_display_links(fact_candidate_files(root, config, all_files)?);
    let facts = MarkdownFactMap::prepare(&plan, sources);
    check_with_files_sources_and_facts(root, config, all_files, &facts)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    facts: &(dyn Any + Send + Sync),
) -> Result<Vec<RuleFinding>> {
    let facts = facts
        .downcast_ref::<MarkdownFactMap>()
        .expect("prepared markdown facts");
    selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let target_roots = target_roots(root, config, rule);
        let skip = skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|p| file_allowed_by_roots_and_skip(root, &skip, p, &target_roots))
            .cloned()
            .collect();
        let files = path_filter::filter_rule_files(root, config, rule, &files)?;
        scan_with_facts(root, &opts, &files, facts)
    })
}
