use super::super::setup;
use super::ROOT_DIR;
use crate::integration_tests::test_config::jest::{JestProjectEntry, JestRawOptions};
use crate::integration_tests::types::{UnreadJestReason, VitestSetupDependency};
use std::path::PathBuf;

pub(super) struct Unread {
    /// `None` is a computed key, which can be any option.
    pub(super) key: Option<&'static str>,
    pub(super) path: PathBuf,
    pub(super) line: u32,
    pub(super) setups: Vec<VitestSetupDependency>,
}

impl Unread {
    /// Marks what the assignment may change, here and in each inline project it can be for.
    pub(super) fn mark(&self, options: &mut JestRawOptions) {
        let may_set = |name| self.key.is_none_or(|key| key == name);
        let at = Some((self.path.as_path(), self.line));
        if may_set("transform") || may_set("preset") || may_set("transformIgnorePatterns") {
            options.transforms.unknown = true;
            options.transforms.ignore = None;
        }
        if may_set("preset") {
            options.transforms.unknown_preset = true;
        }
        if may_set("testMatch") {
            options.widen_for_plan = true;
            options.set_unread("testMatch", at);
        }
        if may_set("testRegex") {
            options.widen_for_plan = true;
            options.set_unread("testRegex", at);
        }
        if may_set("testEnvironment") {
            options.test_environment =
                crate::integration_tests::test_config::jest::JestOption::Unreadable {
                    path: self.path.clone(),
                    line: self.line,
                };
        }
        if may_set("testEnvironmentOptions") {
            options.custom_export_conditions =
                crate::integration_tests::test_config::jest::JestOption::Unreadable {
                    path: self.path.clone(),
                    line: self.line,
                };
        }
        if self.key == Some("moduleNameMapper") {
            options.mapper_unread = true;
            options.unread_mapper_patterns = None;
        }
        if may_set(ROOT_DIR) {
            let reason = if self.key == Some(ROOT_DIR) {
                UnreadJestReason::Assigned
            } else {
                UnreadJestReason::Unreadable
            };
            options.set_unread_with_reason(ROOT_DIR, at, reason);
        }
        setup::add(options, self.setups.iter().cloned());
        for project in options.projects.iter_mut().flatten() {
            if let JestProjectEntry::Inline(project) = project {
                self.mark(project);
            }
        }
    }
}
