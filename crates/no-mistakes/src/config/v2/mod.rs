pub(crate) use super::core_loaders::load_v2_config_from_selected_source_store;
#[doc(hidden)]
pub use super::core_loaders::load_v2_config_with_path;
pub use super::core_loaders::{declared_config, load_v2_config, load_v2_config_from_source_store};
#[doc(hidden)]
pub use no_mistakes_config::v2::effective_v2_config_path_from_visible;
pub use no_mistakes_config::v2::{
    declared_config_from_visible, default_unanalyzable, find_config_root, frontend_apps,
    frontend_apps_lenient, frontend_apps_or_default, load_selection, load_v2_config_from_visible,
    load_v2_config_with, load_v2_config_with_path_from_visible, load_v2_config_with_path_using,
    register_validation_hooks, schema, select_config_from_visible, test_plan, validation_hooks,
    view, AnalysisFallback, ConfigSelection, ConfigValidationHooks, ConfigView,
    DisableDirectivePolicy, EffectiveRuleAnalysis, Effort, FrontendApp, NoMistakesConfig,
    Unanalyzable,
};
pub(crate) use no_mistakes_config::v2::{
    go_work_file, validate_low_alias, GoWorkFile, DEFAULT_POSTGRES_BASELINE_FILE,
};
mod postgres_project_scope;
#[doc(hidden)]
pub use postgres_project_scope::postgres_project_pattern;
#[doc(hidden)]
pub use postgres_project_scope::postgres_root_prefix;

pub mod discover {
    pub use super::super::core_loaders::{
        declared_config, load_v2_config, load_v2_config_from_source_store,
    };
    pub use no_mistakes_config::v2::discover::{
        automatic_v2_config_paths, classify_fragment, declared_config_from_visible,
        effective_v2_config_path_from_visible, find_config_root, go_work_file, go_work_modules,
        load_selection, load_v2_config_from_visible, load_v2_config_with,
        load_v2_config_with_path_from_visible, load_v2_config_with_path_using, parse_sources_quiet,
        parse_v2_config_quiet, select_config_from_visible, ConfigDocument, ConfigSelection,
        GoWorkFile, DEFAULT_BASELINE_FILE,
    };
    pub use no_mistakes_config::v2::NoMistakesConfig;
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
