use super::parse_one;
use no_mistakes_testing_engine::vitest_project_merge::VitestConditions;

fn conditions(source: &str) -> VitestConditions {
    parse_one("jest.config.cjs", source, &[]).vitest_conditions
}

fn json_conditions(source: &str) -> VitestConditions {
    parse_one("jest.config.json", source, &[]).vitest_conditions
}

fn assert_names(actual: &VitestConditions, expected: &[&str]) {
    assert_eq!(actual.names, expected);
    assert_eq!(actual.browser, None);
    assert!(!actual.unknown, "{actual:?}");
}

#[test]
fn node_and_jsdom_environment_defaults_supply_export_conditions() {
    for source in [
        "module.exports = {}",
        r#"module.exports = { testEnvironment: "node" };"#,
        r#"module.exports = { testEnvironment: "jest-environment-node" };"#,
    ] {
        assert_names(&conditions(source), &["node", "node-addons"]);
    }
    for source in [
        r#"module.exports = { testEnvironment: "jsdom" };"#,
        r#"module.exports = { testEnvironment: "jest-environment-jsdom" };"#,
    ] {
        assert_names(&conditions(source), &["browser"]);
    }
}

#[test]
fn explicit_conditions_replace_the_environment_default() {
    let custom = conditions(
        r#"module.exports = {
          testEnvironment: "jsdom",
          testEnvironmentOptions: { customExportConditions: ["server"] },
        };"#,
    );
    assert_names(&custom, &["server"]);
    let empty = conditions(
        r#"module.exports = {
          testEnvironmentOptions: { customExportConditions: [] },
        };"#,
    );
    assert_names(&empty, &[]);
}

#[test]
fn unreadable_conditions_and_unknown_environments_keep_every_target() {
    for source in [
        r#"module.exports = { testEnvironment: "./custom-env.cjs" };"#,
        r#"module.exports = { testEnvironment: process.env.JEST_ENV };"#,
        r#"module.exports = { testEnvironmentOptions: process.env.JEST_ENV_OPTIONS };"#,
        r#"module.exports = { testEnvironmentOptions: { customExportConditions: process.env.JEST_CONDITIONS.split(",") } };"#,
    ] {
        let actual = conditions(source);
        assert!(actual.unknown, "{source}: {actual:?}");
    }
}

#[test]
fn object_spreads_override_environment_conditions_only_after_their_position() {
    let overwritten = conditions(
        r#"module.exports = {
          testEnvironmentOptions: { customExportConditions: ["browser"] },
          ...shared,
        };"#,
    );
    assert!(overwritten.unknown, "{overwritten:?}");
    let restored = conditions(
        r#"module.exports = {
          ...shared,
          testEnvironmentOptions: { customExportConditions: ["browser"] },
        };"#,
    );
    assert_names(&restored, &["browser"]);
}

#[test]
fn assignments_and_object_assign_control_environment_conditions_in_order() {
    let assigned = conditions(
        r#"const config = { testEnvironmentOptions: { customExportConditions: ["browser"] } };
        config.testEnvironmentOptions = { customExportConditions: ["server"] };
        module.exports = config;"#,
    );
    assert_names(&assigned, &["server"]);

    let opaque = conditions(
        r#"const config = { testEnvironmentOptions: { customExportConditions: ["browser"] } };
        Object.assign(config, shared);
        module.exports = config;"#,
    );
    assert!(opaque.unknown, "{opaque:?}");

    let restored = conditions(
        r#"const config = {};
        Object.assign(config, shared);
        config.testEnvironmentOptions = { customExportConditions: ["browser"] };
        module.exports = config;"#,
    );
    assert_names(&restored, &["browser"]);
}

#[test]
fn a_replacing_environment_options_object_restores_the_environment_default() {
    for source in [
        r#"const base = { testEnvironmentOptions: { customExportConditions: ["browser"] } };
        module.exports = { ...base, testEnvironmentOptions: {} };"#,
        r#"const config = { testEnvironmentOptions: { customExportConditions: ["browser"] } };
        config.testEnvironmentOptions = {};
        module.exports = config;"#,
    ] {
        assert_names(&conditions(source), &["node", "node-addons"]);
    }
}

#[test]
fn factory_results_commit_or_keep_environment_conditions_conservatively() {
    let evaluated = conditions(
        r#"function make(config) { return config; }
        module.exports = make({ testEnvironmentOptions: { customExportConditions: ["browser"] } });"#,
    );
    assert_names(&evaluated, &["browser"]);

    let opaque = conditions(
        r#"function make(config) {
          if (process.env.NODE_ENV) return config;
          return {};
        }
        module.exports = make({ testEnvironmentOptions: { customExportConditions: ["browser"] } });"#,
    );
    assert!(opaque.unknown, "{opaque:?}");
}

#[test]
fn json_configs_read_environment_conditions() {
    let custom = json_conditions(
        r#"{
          "testEnvironment": "jsdom",
          "testEnvironmentOptions": { "customExportConditions": ["server"] }
        }"#,
    );
    assert_names(&custom, &["server"]);

    let invalid = json_conditions(
        r#"{
          "testEnvironmentOptions": { "customExportConditions": "browser" }
        }"#,
    );
    assert!(invalid.unknown, "{invalid:?}");
}

#[test]
fn dynamic_preset_marks_inherited_environment_settings_unreadable() {
    use no_mistakes_testing_engine::vitest_project_merge::{
        JestCustomExportConditions, JestEnvironmentSetting,
    };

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
