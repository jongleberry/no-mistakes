pub mod config;
pub mod layouts;
pub mod routes;

pub use config::{
    is_config_file, parse_config_from_program, ConfigValue, SvelteKitConfig, SVELTE_CONFIG_NAMES,
};
pub use layouts::{
    collect_hook_files, collect_layout_and_hook_files, collect_root_hooks_and_params,
    SvelteKitLayoutIndex,
};
pub use routes::{
    classify_route_file, collect_all_route_files_under_root, collect_routes, path_to_route_pattern,
    route_matchers, SvelteRouteFileKind,
};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_fixes;
