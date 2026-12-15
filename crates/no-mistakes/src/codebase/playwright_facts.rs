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
pub(crate) use no_mistakes_playwright::facts::{
    occurrence, paths, selectors, static_exports, test_file_occurrences, test_files, test_patterns,
    text,
};
mod settings;

pub use settings::Settings;
pub(crate) use static_exports::StaticExportValues;
pub(crate) use test_files::DiscoveredTestFile;
