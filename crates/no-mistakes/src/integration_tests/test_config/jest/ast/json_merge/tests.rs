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
