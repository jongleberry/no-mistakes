pub use no_mistakes_playwright::playwright_config::*;

#[path = "playwright_config/selection.rs"]
mod graph_selection;
pub(crate) use graph_selection::{load as load_selected, GraphProjects};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "playwright_config/merge/browser_settings/tests.rs"]
mod browser_settings_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "playwright_config/merge/devices/tests.rs"]
mod device_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
