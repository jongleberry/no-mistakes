use super::{
    extract_setup_list, extract_single_setup, BTreeMap, Expression, JestRawOptions,
    VitestSetupField,
};
use crate::integration_tests::types::VitestSetupDependency;
use std::path::Path;

/// One unread dependency for each setup option that `key` names, or for all without a key.
pub(super) fn unread(
    key: Option<&str>,
    source: &str,
    value: &Expression<'_>,
    path: &Path,
    line: u32,
) -> Vec<VitestSetupDependency> {
    use VitestSetupField::{GlobalSetup, GlobalTeardown, SetupFiles, SetupFilesAfterEnv};
    [SetupFiles, SetupFilesAfterEnv, GlobalSetup, GlobalTeardown]
        .into_iter()
        .filter(|field| key.is_none_or(|key| key == field.as_str()))
        .map(|field| super::super::ast_extract::dynamic_setup(field, source, value, path, line))
        .collect()
}

pub(super) fn add(
    options: &mut JestRawOptions,
    setups: impl IntoIterator<Item = VitestSetupDependency>,
) {
    use VitestSetupField::{GlobalSetup, GlobalTeardown, SetupFiles, SetupFilesAfterEnv};
    for setup in setups {
        match setup.field {
            SetupFiles | SetupFilesAfterEnv => options.setup_files.push(setup),
            GlobalSetup | GlobalTeardown => options.global_setup.push(setup),
        }
    }
}

pub(super) fn replace(
    key: &str,
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    options.setup_files.retain(|dep| dep.field.as_str() != key);
    options.global_setup.retain(|dep| dep.field.as_str() != key);
    match key {
        "setupFiles" | "setupFilesAfterEnv" => {
            options.setup_files.extend(extract_setup_list(
                value,
                bindings,
                source,
                path,
                if key == "setupFilesAfterEnv" {
                    VitestSetupField::SetupFilesAfterEnv
                } else {
                    VitestSetupField::SetupFiles
                },
            ));
        }
        "globalSetup" | "globalTeardown" => {
            if let Some(dep) = extract_single_setup(
                value,
                source,
                path,
                if key == "globalTeardown" {
                    VitestSetupField::GlobalTeardown
                } else {
                    VitestSetupField::GlobalSetup
                },
            ) {
                options.global_setup.push(dep);
            }
        }
        _ => unreachable!(),
    }
}
