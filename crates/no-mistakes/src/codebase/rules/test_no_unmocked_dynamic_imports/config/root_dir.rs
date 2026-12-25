//! The folder `<rootDir>` in a Jest config's matchers resolves against.

use super::discovery::{extract_property_strings, extract_test_property_strings};
use crate::integration_tests::test_config::jest::root_dir::{JestConfigReading, RootDirReading};

/// Whether `<rootDir>` patterns of one config have to be dropped: its
/// `rootDir` cannot be read and is never guessed, so the patterns cannot be
/// pointed at the right folder.
pub(super) fn drop_root_dir_patterns(reading: &JestConfigReading) -> bool {
    matches!(reading.root_dir, RootDirReading::Unreadable { .. })
}

/// Whether one config cannot be used at all: its `rootDir` cannot be read
/// while a matcher or setup file uses `<rootDir>`. The config then contributes
/// no matchers and no setup files and does not fall back to the default test
/// names, because a test checked against a partial setup list, or selected by
/// a name Jest would not use, is a false finding.
pub(super) fn config_unusable(reading: &JestConfigReading, source: &str) -> bool {
    (matches!(reading.root_dir, RootDirReading::Unreadable { .. })
        || reading
            .inline_projects
            .iter()
            .any(|project| matches!(project.root_dir, RootDirReading::Unreadable { .. })))
        && uses_root_dir(source)
}

/// Drops `<rootDir>` patterns when the config's `rootDir` cannot be read.
pub(super) fn keep_readable(patterns: Vec<String>, drop_root_dir: bool) -> Vec<String> {
    if !drop_root_dir {
        return patterns;
    }
    patterns
        .into_iter()
        .filter(|pattern| !pattern.contains("<rootDir>"))
        .collect()
}

pub(super) fn uses_root_dir(source: &str) -> bool {
    let mut patterns = extract_property_strings(source, "testMatch");
    patterns.extend(extract_test_property_strings(source, "setupFiles"));
    patterns.extend(extract_property_strings(source, "setupFiles"));
    patterns.extend(extract_property_strings(source, "setupFilesAfterEnv"));
    patterns.iter().any(|pattern| pattern.contains("<rootDir>"))
}
