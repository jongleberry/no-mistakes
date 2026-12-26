mod visible;

#[cfg(test)]
use crate::config::v2::NoMistakesConfig;

pub(crate) use crate::codebase::testing_analysis::matcher_properties::{
    extract_property_strings, extract_test_regexes,
};
pub(crate) use crate::codebase::testing_analysis::runner_filter::build_globset;

use std::path::PathBuf;

pub(super) use visible::{config_files_from_visible, runner_config_files_from_visible};

pub(super) use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::matcher_properties::{
    build_regexes, extract_test_property_strings,
};
pub(super) use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::setups::Runner;
pub(super) struct ConfigFile {
    pub path: PathBuf,
    pub(super) runner: Runner,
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

#[cfg(test)]
pub(super) fn config_files(root: &std::path::Path, config: &NoMistakesConfig) -> Vec<ConfigFile> {
    let visible_files = crate::codebase::ts_source::discover_files(root, &[]);
    config_files_from_visible(root, config, &visible_files)
}

#[cfg(test)]
mod tests;
