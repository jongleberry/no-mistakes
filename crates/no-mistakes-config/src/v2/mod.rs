mod analysis_policy;
#[doc(hidden)]
pub use analysis_policy::validate_low_alias;
pub use analysis_policy::{
    default_unanalyzable, AnalysisFallback, EffectiveRuleAnalysis, Effort, Unanalyzable,
};
pub mod discover;
pub mod frontend_apps;
mod postgres_project_scope;
#[doc(hidden)]
pub use postgres_project_scope::{
    apply_effects as apply_postgres_project_scope_effects,
    materialize as materialize_postgres_project_scope, narrow as postgres_project_scope_narrow,
    postgres_project_pattern, postgres_root_prefix,
};
pub mod schema;
pub mod test_plan;
pub mod validation_hooks;
pub mod view;

pub use validation_hooks::{register_validation_hooks, ConfigValidationHooks};

#[doc(hidden)]
pub use discover::{
    automatic_v2_config_paths, effective_v2_config_path_from_visible, go_work_file,
    go_work_modules, parse_v2_config_quiet, GoWorkFile,
    DEFAULT_BASELINE_FILE as DEFAULT_POSTGRES_BASELINE_FILE,
};
pub use discover::{
    declared_config_from_visible, find_config_root, load_selection, load_v2_config_from_visible,
    load_v2_config_with, load_v2_config_with_path_from_visible, load_v2_config_with_path_using,
    select_config_from_visible, ConfigSelection,
};
pub use frontend_apps::{
    frontend_apps, frontend_apps_lenient, frontend_apps_or_default, FrontendApp,
};
pub use schema::{DisableDirectivePolicy, NoMistakesConfig};
#[doc(hidden)]
pub use view::project_relative_glob;
pub use view::ConfigView;
