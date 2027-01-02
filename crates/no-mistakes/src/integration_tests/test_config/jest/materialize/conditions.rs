use super::super::{JestOption, JestRawOptions};
use no_mistakes_testing_engine::vitest_project_merge::VitestConditions;
use std::path::PathBuf;

/// Jest 29.7's `jest-environment-node` uses `['node', 'node-addons']` and
/// `jest-environment-jsdom` uses `['browser']`; an explicit custom list replaces either default.
pub(super) fn resolve(options: &JestRawOptions) -> (VitestConditions, Option<(PathBuf, u32)>) {
    match &options.custom_export_conditions {
        JestOption::Known { value, .. } => (known(value.clone()), None),
        JestOption::Unreadable { path, line } => (unknown(), Some((path.clone(), *line))),
        JestOption::Inherit | JestOption::Absent => environment_defaults(options),
    }
}

fn environment_defaults(options: &JestRawOptions) -> (VitestConditions, Option<(PathBuf, u32)>) {
    match &options.test_environment {
        JestOption::Inherit | JestOption::Absent => (node_defaults(), None),
        JestOption::Known { value, path, line } => match value.as_str() {
            "node" | "jest-environment-node" => (node_defaults(), None),
            "jsdom" | "jest-environment-jsdom" => (known(vec!["browser".into()]), None),
            _ => (unknown(), Some((path.clone(), *line))),
        },
        JestOption::Unreadable { path, line } => (unknown(), Some((path.clone(), *line))),
    }
}

fn node_defaults() -> VitestConditions {
    known(vec!["node".into(), "node-addons".into()])
}

fn known(names: Vec<String>) -> VitestConditions {
    VitestConditions {
        names,
        browser: None,
        unknown: false,
    }
}

fn unknown() -> VitestConditions {
    VitestConditions {
        names: Vec::new(),
        browser: None,
        unknown: true,
    }
}

use super::super::docblock;
use no_mistakes_testing_engine::vitest_project_merge::{
    JestCustomExportConditions, JestEnvironmentSetting, JestEnvironmentSettings,
};

pub(super) fn environment_settings(
    options: &JestRawOptions,
) -> no_mistakes_testing_engine::vitest_project_merge::JestEnvironmentSettings {
    let environment = match &options.test_environment {
        JestOption::Inherit | JestOption::Absent => JestEnvironmentSetting::Node,
        JestOption::Known { value, .. } => docblock::environment_setting(value),
        JestOption::Unreadable { .. } => JestEnvironmentSetting::Unknown,
    };
    let custom_conditions = match &options.custom_export_conditions {
        JestOption::Inherit | JestOption::Absent => JestCustomExportConditions::Absent,
        JestOption::Known { value, .. } => JestCustomExportConditions::Known(value.clone()),
        JestOption::Unreadable { .. } => JestCustomExportConditions::Unknown,
    };
    JestEnvironmentSettings {
        environment,
        custom_conditions,
    }
}
