//! Merges parsed JSON Jest base config options into `options` in `Object.assign` order.

use super::JestRawOptions;
use std::collections::BTreeSet;

pub(super) fn apply_json_options(target: &mut JestRawOptions, parsed: JestRawOptions) {
    target.transforms.overlay(parsed.transforms);
    if parsed.display_name.is_some() {
        target.display_name = parsed.display_name;
    }
    if !parsed.test_environment.is_inherit() {
        target.test_environment = parsed.test_environment;
    }
    if !parsed.custom_export_conditions.is_inherit() {
        target.custom_export_conditions = parsed.custom_export_conditions;
    }
    if parsed.root_dir.is_some() {
        target.root_dir = parsed.root_dir;
    }
    if parsed.roots.is_some() {
        target.roots = parsed.roots;
    }
    if parsed.test_match.is_some() {
        target.test_match = parsed.test_match;
    }
    if parsed.test_regex.is_some() {
        target.test_regex = parsed.test_regex;
    }
    if parsed.test_path_ignore_patterns.is_some() {
        target.test_path_ignore_patterns = parsed.test_path_ignore_patterns;
    }
    target.test_match_has_dynamic |= parsed.test_match_has_dynamic;
    target.test_regex_has_dynamic |= parsed.test_regex_has_dynamic;
    target.widen_for_plan |= parsed.widen_for_plan;
    target.partly_read |= parsed.partly_read;
    target.roots_unread |= parsed.roots_unread;
    target.mapper_unread |= parsed.mapper_unread;

    let mut setup_fields: BTreeSet<_> = parsed.setup_files.iter().map(|s| s.field).collect();
    setup_fields.extend(parsed.explicit_setup_fields.iter().copied().filter(|f| {
        matches!(
            f,
            crate::integration_tests::types::VitestSetupField::SetupFiles
                | crate::integration_tests::types::VitestSetupField::SetupFilesAfterEnv
        )
    }));
    if !setup_fields.is_empty() {
        target
            .setup_files
            .retain(|s| !setup_fields.contains(&s.field));
        target.setup_files.extend(parsed.setup_files);
    }
    let mut global_fields: BTreeSet<_> = parsed.global_setup.iter().map(|s| s.field).collect();
    global_fields.extend(parsed.explicit_setup_fields.iter().copied().filter(|f| {
        matches!(
            f,
            crate::integration_tests::types::VitestSetupField::GlobalSetup
                | crate::integration_tests::types::VitestSetupField::GlobalTeardown
        )
    }));
    if !global_fields.is_empty() {
        target
            .global_setup
            .retain(|s| !global_fields.contains(&s.field));
        target.global_setup.extend(parsed.global_setup);
    }
    target
        .explicit_setup_fields
        .extend(parsed.explicit_setup_fields);
    if parsed.explicit_module_name_mapper || !parsed.module_name_mapper.is_empty() {
        target.explicit_module_name_mapper = true;
        target.module_name_mapper = parsed.module_name_mapper;
    }
    if parsed.deadlines.case.is_some() {
        target.deadlines.case = parsed.deadlines.case;
    }
    if parsed.projects.is_some() {
        target.projects = parsed.projects;
    }
    target.unread.extend(parsed.unread);
}

#[cfg(test)]
mod tests;
