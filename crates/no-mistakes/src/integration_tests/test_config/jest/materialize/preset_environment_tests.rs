use super::super::{parse_one, JestOption, JestRawOptions};
use super::{preset_environment, MaterializeContext};
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use no_mistakes_testing_engine::vitest_project_merge::{
    JestCustomExportConditions, JestEnvironmentSetting, VitestConditions,
};
use std::path::Path;

fn conditions(source: &str) -> VitestConditions {
    parse_one("jest.config.cjs", source, &[]).vitest_conditions
}

fn assert_names(actual: &VitestConditions, expected: &[&str]) {
    assert_eq!(actual.names, expected);
    assert_eq!(actual.browser, None);
    assert!(!actual.unknown, "{actual:?}");
}

#[test]
fn merge_marks_only_inherited_keys_unreadable_when_preset_is_unknown() {
    let root = Path::new("/repo");
    let visible = crate::fx::PathSet::default();
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig, None);
    let resolver = ScopedImportResolver::from_visible(&catalog, &visible);
    let ctx = MaterializeContext {
        root,
        raw_config: "jest.config.cjs",
        config_dir: root,
        visible_files: Some(&visible),
        resolver: &resolver,
        with_matchers: false,
    };
    let mut options = JestRawOptions {
        test_environment: JestOption::Known {
            value: "jsdom".into(),
            path: root.join("jest.config.cjs"),
            line: 2,
        },
        ..Default::default()
    };
    options.transforms.unknown_preset = true;
    preset_environment::merge(&ctx, &mut options, None);
    assert!(matches!(
        options.test_environment,
        JestOption::Known { ref value, .. } if value == "jsdom"
    ));
    assert!(matches!(
        options.custom_export_conditions,
        JestOption::Unreadable { ref path, line: 1 } if path == &root.join("jest.config.cjs")
    ));
}

#[test]
fn dynamic_preset_marks_inherited_environment_settings_unreadable() {
    let dynamic = parse_one(
        "jest.config.cjs",
        r#"module.exports = { preset: getPreset() };"#,
        &[],
    );
    assert!(
        dynamic.vitest_conditions.unknown,
        "{:?}",
        dynamic.vitest_conditions
    );
    assert!(matches!(
        dynamic.jest_environment.environment,
        JestEnvironmentSetting::Unknown
    ));
    assert!(matches!(
        dynamic.jest_environment.custom_conditions,
        JestCustomExportConditions::Unknown
    ));

    let env_only = parse_one(
        "jest.config.cjs",
        r#"module.exports = { preset: getPreset(), testEnvironment: "jsdom" };"#,
        &[],
    );
    assert!(
        env_only.vitest_conditions.unknown,
        "{:?}",
        env_only.vitest_conditions
    );
    assert!(matches!(
        env_only.jest_environment.environment,
        JestEnvironmentSetting::Jsdom
    ));
    assert!(matches!(
        env_only.jest_environment.custom_conditions,
        JestCustomExportConditions::Unknown
    ));

    let both_set = parse_one(
        "jest.config.cjs",
        r#"module.exports = { preset: getPreset(), testEnvironment: "jsdom", testEnvironmentOptions: {} };"#,
        &[],
    );
    assert_names(&both_set.vitest_conditions, &["browser"]);

    let custom_only = parse_one(
        "jest.config.cjs",
        r#"module.exports = { preset: getPreset(), testEnvironmentOptions: { customExportConditions: ["browser"] } };"#,
        &[],
    );
    assert_names(&custom_only.vitest_conditions, &["browser"]);
    assert!(matches!(
        custom_only.jest_environment.environment,
        JestEnvironmentSetting::Unknown
    ));
    assert!(matches!(
        &custom_only.jest_environment.custom_conditions,
        JestCustomExportConditions::Known(list) if list == &["browser"]
    ));

    let conditional = parse_one(
        "jest.config.cjs",
        r#"const config = {};
        if (process.env.CI) { config.preset = "./p.cjs"; }
        module.exports = config;"#,
        &[],
    );
    assert!(
        conditional.vitest_conditions.unknown,
        "{:?}",
        conditional.vitest_conditions
    );
}

#[test]
fn test_environment_options_call_spread_is_unreadable_and_computed_literal_key_is_read() {
    let call_spread = conditions(
        r#"module.exports = {
          testEnvironmentOptions: { ...helper({ foo: 1 }) },
        };"#,
    );
    assert!(call_spread.unknown, "{call_spread:?}");

    let bound_call_spread = conditions(
        r#"const extra = helper({ foo: 1 });
        module.exports = { testEnvironmentOptions: { ...extra } };"#,
    );
    assert!(bound_call_spread.unknown, "{bound_call_spread:?}");

    let computed_nested = conditions(
        r#"module.exports = {
          testEnvironmentOptions: { ["customExportConditions"]: ["browser"] },
        };"#,
    );
    assert_names(&computed_nested, &["browser"]);

    let computed_both = conditions(
        r#"module.exports = {
          ["testEnvironment"]: "jsdom",
          ["testEnvironmentOptions"]: { ["customExportConditions"]: ["server"] },
        };"#,
    );
    assert_names(&computed_both, &["server"]);
}
