//! The options of a Jest config or of one inline project, as they are written.

use crate::integration_tests::types::{DeclaredDeadlines, UnreadJestOption, VitestSetupDependency};
use std::path::Path;

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct JestRawOptions {
    pub(in crate::integration_tests::test_config) display_name: Option<String>,
    pub(in crate::integration_tests::test_config) root_dir: Option<String>,
    pub(in crate::integration_tests::test_config) roots: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) test_match: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) test_match_has_dynamic: bool,
    pub(in crate::integration_tests::test_config) test_regex_has_dynamic: bool,
    pub(in crate::integration_tests::test_config) test_regex: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) test_path_ignore_patterns: Option<Vec<String>>,
    pub(in crate::integration_tests::test_config) setup_files: Vec<VitestSetupDependency>,
    pub(in crate::integration_tests::test_config) global_setup: Vec<VitestSetupDependency>,
    pub(in crate::integration_tests::test_config) module_name_mapper: Vec<(String, Vec<String>)>,
    pub(in crate::integration_tests::test_config) deadlines: DeclaredDeadlines,
    pub(in crate::integration_tests::test_config) projects: Option<Vec<JestProjectEntry>>,
    pub(in crate::integration_tests::test_config) unread: Vec<UnreadJestOption>,
}

impl JestRawOptions {
    /// A later value of an option replaces an earlier one that could not be read.
    pub(super) fn set_unread(&mut self, key: &'static str, at: Option<(&Path, u32)>) {
        self.unread.retain(|unread| unread.key != key);
        self.unread.extend(at.map(|(path, line)| UnreadJestOption {
            key,
            path: path.to_path_buf(),
            line,
        }));
    }
}

#[derive(Clone)]
pub(in crate::integration_tests::test_config) enum JestProjectEntry {
    Inline(Box<JestRawOptions>),
    Path(String),
    Dynamic { line: u32 },
}
