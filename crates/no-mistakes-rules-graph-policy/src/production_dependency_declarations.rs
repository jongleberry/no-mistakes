//! Reject production imports of a package the owning `package.json` does not
//! declare under an allowed dependency field (`dependencies`,
//! `optionalDependencies`, `peerDependencies` by default).

mod discovery;
mod findings;
mod manifest;
mod reachability;
mod scan;
mod specifier;

use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::rules::production_dependency_declarations::{
    workspace_roots, Options,
};
use no_mistakes_core::codebase::ts_resolver::ScopedImportResolver;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str =
    no_mistakes_core::codebase::rules::production_dependency_declarations::RULE_ID;

pub(crate) use no_mistakes_core::codebase::rules::production_dependency_declarations::import_fact_plan;

pub fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: Option<&dyn TsFactLookup>,
    resolver: &ScopedImportResolver<'_>,
) -> Result<Vec<RuleFinding>> {
    no_mistakes_core::codebase::rules::selected_files::run_parallel_rule_applications(
        config,
        RULE_ID,
        &|rule| {
            let opts: Options = rule.try_rule_options()?;
            let anchor =
                no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor::resolve(
                    root,
                    config,
                    Some(sources),
                    rule,
                );
            let workspace_roots = match workspace_roots(root, &opts) {
                Ok(roots) => roots,
                Err(message) => {
                    return Ok(vec![findings::config(
                        &anchor,
                        anchor.option_line("workspaceRoots"),
                        &message,
                    )])
                }
            };
            let skip = no_mistakes_core::codebase::rules::skip_dir_set(config);
            let files: Vec<PathBuf> = all_files
                .iter()
                .filter(|p| {
                    no_mistakes_core::codebase::rules::file_allowed_by_roots_and_skip(
                        root,
                        &skip,
                        p,
                        &workspace_roots,
                    )
                })
                .cloned()
                .collect();
            let filter = no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(
                root, config, rule,
            )?;
            let input = scan::ScanInput {
                sources,
                facts,
                resolver,
                anchor: &anchor,
                report_filter: &filter,
            };
            scan::run(root, &workspace_roots, &opts, &files, &input)
        },
    )
}

#[cfg(test)]
mod tests;
