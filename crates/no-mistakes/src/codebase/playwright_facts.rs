pub(crate) mod integration {
    pub use no_mistakes_playwright::facts::integration::*;

    pub(crate) fn configured(config: &crate::config::v2::NoMistakesConfig) -> bool {
        !config.tests.playwright.route_coverage_sources.is_empty()
            || config
                .tests
                .playwright
                .apps
                .values()
                .any(|app| !app.route_coverage_sources.is_empty())
    }
}
#[doc(hidden)]
pub use no_mistakes_playwright::facts::test_patterns;
pub(crate) use no_mistakes_playwright::facts::{
    occurrence, paths, selectors, static_exports, test_file_occurrences, test_files, text,
};
mod settings;

/// Page discovery and matching share the same app settings and file universe.
/// Build the index lazily because some consumers only need the inventory.
#[derive(Default)]
pub struct PlaywrightRouteScan {
    pub(crate) pages: std::sync::OnceLock<std::sync::Arc<Vec<crate::routes::Route>>>,
    pub(crate) mapped:
        std::sync::OnceLock<std::sync::Arc<no_mistakes_playwright::analysis::context::RouteIndex>>,
}

pub use settings::Settings;
pub(crate) use static_exports::StaticExportValues;
pub(crate) use test_files::DiscoveredTestFile;
