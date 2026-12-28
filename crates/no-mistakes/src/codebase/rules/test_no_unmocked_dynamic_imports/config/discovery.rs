mod visible;

pub use no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::matcher_properties::{
    build_regexes, extract_property_strings, extract_test_property_strings, extract_test_regexes,
};
pub use no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::runner_filter::build_globset;

use std::path::PathBuf;

pub use visible::{config_files_from_visible, runner_config_files_from_visible};

pub use no_mistakes_testing_engine::test_no_unmocked_dynamic_imports::runner::Runner;
pub struct ConfigFile {
    pub path: PathBuf,
    pub runner: Runner,
}

impl ConfigFile {
    pub fn includes(&self, source: &str) -> Vec<String> {
        let mut includes = match self.runner {
            Runner::Vitest => extract_test_property_strings(source, "include"),
            Runner::Jest | Runner::Playwright => extract_property_strings(source, "testMatch"),
        };
        if includes.is_empty() && !self.has_configured_matcher(source) {
            for pattern in crate::codebase::dependencies::VITEST_JEST_TEST_GLOBS {
                includes.push((*pattern).to_string());
            }
        }
        includes
    }

    fn has_configured_matcher(&self, source: &str) -> bool {
        match self.runner {
            Runner::Vitest => !extract_test_property_strings(source, "include").is_empty(),
            Runner::Jest | Runner::Playwright => {
                !extract_property_strings(source, "testMatch").is_empty()
                    || !extract_test_regexes(source).is_empty()
            }
        }
    }
}
