pub use no_mistakes_core::codebase::postgres_analysis::{
    CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest,
};
use no_mistakes_core::config::v2::NoMistakesConfig;

/// No live catalog, no allowance to audit, and no rule that reads a catalog.
pub(super) fn asks_for_nothing(
    request: &CatalogCheckRequest<'_>,
    config: &NoMistakesConfig,
) -> bool {
    request.connection_env.is_none()
        && config.postgres_catalog.allow.is_empty()
        && super::applications(config).next().is_none()
}
