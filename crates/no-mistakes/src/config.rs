pub use no_mistakes_config::{
    find_automatic_config_path_from_visible, find_automatic_config_path_with,
    load_config_from_visible, load_config_with, parse_config, resolve, source_locations,
    CONFIG_EXTENSIONS,
};
pub(crate) use no_mistakes_config::{jsonc_parse_options, require_in_root};

mod core_loaders;
pub use core_loaders::{find_automatic_config_path, load_config, resolve_config};

pub mod resolved {
    pub use super::core_loaders::resolve_config;
    pub use no_mistakes_config::resolved::{
        resolve_loaded_config, ResolvedConfig, ResolvedFrameworkTriggers, ResolvedFrontendApp,
        ResolvedPlaywright, ResolvedPlaywrightApp, ResolvedTrigger,
    };
}

pub mod v2;

#[cfg(test)]
mod tests;
