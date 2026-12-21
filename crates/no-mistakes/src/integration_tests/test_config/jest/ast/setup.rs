use super::{
    extract_setup_list, extract_single_setup, BTreeMap, Expression, JestRawOptions,
    VitestSetupField,
};
use std::path::Path;
pub(super) fn unknown(
    options: &mut JestRawOptions,
    source: &str,
    value: &Expression<'_>,
    path: &Path,
    line: u32,
) {
    use VitestSetupField::{GlobalSetup, GlobalTeardown, SetupFiles, SetupFilesAfterEnv};
    for field in [SetupFiles, SetupFilesAfterEnv, GlobalSetup, GlobalTeardown] {
        let dep = super::super::ast_extract::dynamic_setup(field, source, value, path, line);
        match field {
            SetupFiles | SetupFilesAfterEnv => options.setup_files.push(dep),
            GlobalSetup | GlobalTeardown => options.global_setup.push(dep),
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
