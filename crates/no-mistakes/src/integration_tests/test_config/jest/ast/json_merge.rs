//! Merges parsed JSON Jest base config options into `options` in `Object.assign` order.

use super::JestRawOptions;
use std::collections::BTreeSet;

pub(super) fn apply_json_options(target: &mut JestRawOptions, parsed: JestRawOptions) {
    if parsed.display_name.is_some() {
        target.display_name = parsed.display_name;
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

    let setup_fields: BTreeSet<_> = parsed.setup_files.iter().map(|s| s.field).collect();
    if !setup_fields.is_empty() {
        target
            .setup_files
            .retain(|s| !setup_fields.contains(&s.field));
        target.setup_files.extend(parsed.setup_files);
    }
    let global_fields: BTreeSet<_> = parsed.global_setup.iter().map(|s| s.field).collect();
    if !global_fields.is_empty() {
        target
            .global_setup
            .retain(|s| !global_fields.contains(&s.field));
        target.global_setup.extend(parsed.global_setup);
    }
    if !parsed.module_name_mapper.is_empty() {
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
mod tests {
    use super::apply_json_options;
    use crate::integration_tests::test_config::jest::json::parse_json_options;
    use std::path::Path;

    #[test]
    fn merges_all_json_fields_overwriting_existing_values() {
        let mut target = parse_json_options(
            Path::new("a.json"),
            r#"{
              "displayName": "old",
              "rootDir": "old",
              "roots": ["<rootDir>/old"],
              "testMatch": ["**/*.old.js"],
              "testRegex": "old",
              "testPathIgnorePatterns": ["/old/"],
              "setupFiles": ["<rootDir>/old-env.js"],
              "globalSetup": "<rootDir>/old-global.js",
              "moduleNameMapper": { "^@old$": "<rootDir>/old.js" },
              "testTimeout": 1000,
              "projects": ["<rootDir>/old-proj"]
            }"#,
        )
        .unwrap();
        let next = parse_json_options(
            Path::new("b.json"),
            r#"{
              "displayName": "new",
              "rootDir": "new",
              "roots": ["<rootDir>/new"],
              "testMatch": ["**/*.new.js"],
              "testRegex": "new",
              "testPathIgnorePatterns": ["/new/"],
              "setupFiles": ["<rootDir>/new-env.js"],
              "globalSetup": "<rootDir>/new-global.js",
              "moduleNameMapper": { "^@new$": "<rootDir>/new.js" },
              "testTimeout": 2000,
              "projects": ["<rootDir>/new-proj"]
            }"#,
        )
        .unwrap();

        apply_json_options(&mut target, next);

        assert_eq!(target.display_name.as_deref(), Some("new"));
        assert_eq!(target.root_dir.as_deref(), Some("new"));
        assert_eq!(
            target.roots.as_deref(),
            Some(["<rootDir>/new".to_string()].as_slice())
        );
        assert_eq!(
            target.test_regex.as_deref(),
            Some(["new".to_string()].as_slice())
        );
        assert_eq!(
            target.test_path_ignore_patterns.as_deref(),
            Some(["/new/".to_string()].as_slice())
        );
        assert_eq!(target.setup_files.len(), 1);
        assert_eq!(target.global_setup.len(), 1);
        assert_eq!(target.module_name_mapper.len(), 1);
        assert!(target.deadlines.case.is_some());
        assert_eq!(target.projects.as_ref().map(Vec::len), Some(1));
    }
}
