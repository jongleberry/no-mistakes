mod ast_nav;
pub(crate) use ast_nav::{lookup_skipping, Property};
mod export;
pub(crate) use export::imported_default_line;
mod literals;
mod load;
mod merge;
mod parse;
mod selection;
mod types;
mod writes;
pub(crate) use selection::{load as load_selected, GraphProjects};
pub(crate) use writes::{exclude_written, exclude_written_profiles};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
use load::select_loaded;
pub(crate) use load::{load_configs_with_sources, load_many_with_sources, select_loaded_for_rules};
pub use load::{load_many, load_partial_with_sources};
pub use merge::DEFAULT_TEST_ID_ATTRIBUTE;
pub use parse::parse;
pub(crate) use parse::UnresolvedProjects;
pub use types::{PlaywrightConfig, TestProject};

mod partial_identity;
pub(crate) use partial_identity::config_name_with_sources;

pub(crate) fn validate_directory_accessor(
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

pub(crate) fn filter_runner_bindings<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    bindings: &mut std::collections::BTreeMap<String, &'a oxc_ast::ast::Expression<'a>>,
    path: &std::path::Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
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
