mod caller_alias;
pub mod ext;
pub(crate) mod ext_file_impl;
pub(crate) mod ext_impl;
#[doc(hidden)]
pub mod file;
#[doc(hidden)]
pub mod map;
pub(crate) use map::prepare;
pub(crate) mod relative_scope;
pub(crate) mod source_demand;

pub use no_mistakes_core::codebase::check_facts::{SqlApplicationFacts, SqlFactContext};

pub(crate) fn configure_profiles(
    root: &std::path::Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan,
) -> anyhow::Result<()> {
    super::assign_check_embedded_sql_options(root, config, plan)?;
    super::configure_executor_warnings(root, config, plan)?;
    plan.postgres_schema_catalog_paths =
        super::configured_schema_catalog_paths(config, super::SCHEMA_CATALOG_RULE_IDS)?;
    Ok(())
}
