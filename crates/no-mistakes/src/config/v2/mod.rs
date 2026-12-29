mod analysis_policy;
pub(crate) use analysis_policy::validate_low_alias;
pub use analysis_policy::{AnalysisFallback, EffectiveRuleAnalysis, Effort, Unanalyzable};
pub mod discover;
pub mod frontend_apps;
mod postgres_project_scope;
pub(crate) use postgres_project_scope::{postgres_project_pattern, postgres_root_prefix};
pub mod schema;
pub mod test_plan;
pub mod validation_hooks;
pub mod view;

pub use validation_hooks::{register_validation_hooks, ConfigValidationHooks};

#[doc(hidden)]
pub use discover::load_v2_config_from_source_store;
pub use discover::{
    declared_config, find_config_root, load_v2_config, load_v2_config_from_visible,
};
pub(crate) use discover::{
    effective_v2_config_path_from_visible, go_work_modules,
    load_v2_config_from_selected_source_store, load_v2_config_with_path,
    select_config_from_visible,
};
pub use frontend_apps::{
    frontend_apps, frontend_apps_lenient, frontend_apps_or_default, FrontendApp,
};
pub use schema::{DisableDirectivePolicy, NoMistakesConfig};
pub(crate) use view::project_relative_glob;
pub use view::ConfigView;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(crate) use discover::DEFAULT_BASELINE_FILE as DEFAULT_POSTGRES_BASELINE_FILE;
