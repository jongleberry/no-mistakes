pub mod ast_nav;
pub use ast_nav::{lookup_skipping, Property};
mod export;
pub use export::imported_default_line;
pub mod literals;
pub mod load;
pub mod merge;
pub mod parse;
mod project_change;
pub use project_change::outside_projects;
pub mod selection;
pub mod types;
pub mod writes;
pub use writes::{exclude_written, exclude_written_profiles};

#[cfg(test)]
mod tests;

pub use load::{
    load_configs_with_sources, load_many_with_sources, resolved_config_path, select_loaded,
    select_loaded_for_rules,
};
pub use load::{load_many, load_partial_with_sources};
pub use merge::{
    collect_unreadable, omitted_spread_starts, project_use_urls, read_browser_settings,
    spread_omits_key, supplied_urls, written_urls, BrowserSetting, DeviceNames,
    DEFAULT_TEST_ID_ATTRIBUTE,
};
pub use parse::{parse, GraphProjectResolver, RecoveredProjects, UnresolvedProjects};
pub use selection::load_with_resolver;
pub use types::{ParsedOptions, PlaywrightConfig, TestProject, UnreadableBrowserSetting};

mod partial_identity;
pub use partial_identity::config_name_with_sources;

pub fn validate_directory_accessor(
    accessor: Option<&std::path::Path>,
    name: Option<&str>,
) -> anyhow::Result<()> {
    if let Some(path) = accessor {
        let project = name
            .map(|name| format!(" (project {name})"))
            .unwrap_or_default();
        anyhow::bail!(
            "{}: unsupported method or accessor for testDir{project}",
            path.display()
        );
    }
    Ok(())
}

pub fn filter_runner_bindings<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    bindings: &mut std::collections::BTreeMap<String, &'a oxc_ast::ast::Expression<'a>>,
    path: &std::path::Path,
    sources: Option<&dyn no_mistakes_ts_analysis::source_access::SourceAccess>,
    should_remove: impl Fn(&str, bool) -> bool,
) {
    writes::filter_bindings(
        program,
        bindings,
        false,
        None,
        Some(writes::ImportContext { path, sources }),
        should_remove,
    );
}
