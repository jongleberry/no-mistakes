use super::path_filter::GlobMatcher;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::ts_source::{relative_slash_path, TS_JS_EXTENSIONS};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

use compile::compile_options;
use no_mistakes_postgres_rules::generated_column_predicates::CompiledOptions;
pub use no_mistakes_postgres_rules::generated_column_predicates::RULE_ID;
pub(in crate::codebase::rules) use no_mistakes_postgres_rules::generated_column_predicates::{
    compile, Options,
};
mod scan;
pub(crate) use check_with_files as check;

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    check_applications(root, config, all_files, sources, facts)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &std::sync::Arc<crate::codebase::ts_source::SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let facts = crate::codebase::postgres::prepare_rule_sql_facts(
        root,
        all_files,
        std::sync::Arc::clone(sources),
        config,
        &[RULE_ID],
    )?;
    let mut findings = check_applications(root, config, all_files, sources, &facts)?;
    findings.extend(
        super::postgres_unanalyzable_schema::diagnostics_for_rule(
            root, config, all_files, &facts, RULE_ID,
        )?
        .findings,
    );
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn check_applications(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let all: Result<Vec<super::PostgresFindings>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| -> Result<super::PostgresFindings> {
            let opts: Options = rule.try_rule_options()?;
            let compiled = compile_options(&opts)?;
            let target_roots = super::target_roots(root, config, rule);
            let skip = super::skip_dir_set(config);
            let files: Vec<PathBuf> = all_files
                .iter()
                .filter(|path| {
                    super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots)
                })
                .cloned()
                .collect();
            let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
            let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
            let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
            let query_files: Vec<PathBuf> = files
                .iter()
                .filter(|path| allowed(root, path, &include, &exclude))
                .cloned()
                .collect();
            let schema_files =
                crate::codebase::postgres::postgres_sql_paths(root, &files, &compiled.schema)?;
            let query_set = crate::codebase::check_facts::PathMembership::new(&query_files);
            let schema_set = crate::codebase::check_facts::PathMembership::new(&schema_files);
            let files: Vec<_> = files
                .into_iter()
                .filter(|path| query_set.contains(path) || schema_set.contains(path))
                .collect();
            let view = facts.for_sql_application(index, rule.name.as_deref());
            let anchor =
                super::config_diagnostic::ConfigAnchor::resolve(root, config, Some(sources), rule);
            scan::scan(
                root,
                &compiled,
                &files,
                &query_files,
                sources,
                view.as_ref()
                    .map_or(facts as &dyn SqlFactContext, |view| view),
                &anchor,
            )
        })
        .collect();
    let findings: super::PostgresFindings = all?.into_iter().flatten().collect();
    Ok(findings.finish())
}

fn allowed(root: &Path, path: &Path, include: &GlobMatcher, exclude: &GlobMatcher) -> bool {
    let rel = relative_slash_path(root, path);
    let included = if include.is_empty() {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext == "sql" || TS_JS_EXTENSIONS.contains(&ext))
    } else {
        include.is_match(&rel)
    };
    included && (exclude.is_empty() || !exclude.is_match(&rel))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod history_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod options_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
