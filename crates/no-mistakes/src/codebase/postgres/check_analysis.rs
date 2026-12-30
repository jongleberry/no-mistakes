mod caller_alias;
pub(crate) mod file;
#[doc(hidden)]
pub mod map;
pub(crate) use map::prepare;
pub(crate) mod relative_scope;
pub(crate) mod source_demand;

pub use map::{SqlApplicationFacts, SqlFactContext};

pub(crate) fn configure_profiles(
    root: &std::path::Path,
    config: &crate::config::v2::NoMistakesConfig,
    plan: &mut crate::codebase::check_facts::CheckFactPlan,
) -> anyhow::Result<()> {
    super::assign_check_embedded_sql_options(root, config, plan)?;
    super::configure_executor_warnings(root, config, plan)?;
    plan.postgres_schema_catalog_paths =
        super::configured_schema_catalog_paths(config, super::SCHEMA_CATALOG_RULE_IDS)?;
    Ok(())
}
