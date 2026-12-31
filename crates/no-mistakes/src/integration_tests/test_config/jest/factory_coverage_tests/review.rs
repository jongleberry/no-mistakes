// no-mistakes-disable-file test-correspondence: covers PR 11164 review regression fixtures
use super::parse_fixture;
use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;

#[test]
fn covers_review_regressions() {
    let ext = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./module-ext-factory.cjs"); module.exports = make({});"#,
    );
    assert!(matches!(
        ext.jest.as_ref().map(|j| &j.module_extensions),
        Some(ModuleExtensions::Known(exts)) if exts == &["js", "vue"]
    ));

    let base_roots = parse_fixture(
        "jest.config.cjs",
        r#"const base = require("./base-roots-assign.cjs"); module.exports = { ...base };"#,
    );
    let warn = base_roots
        .vitest_setup
        .iter()
        .find(|s| s.dynamic_expression.is_some())
        .expect("base cfg.roots assignment warning");
    assert_eq!(warn.declaration_line, 2, "{warn:?}");
    assert_eq!(
        warn.dynamic_expression.as_deref(),
        Some(r#"["<rootDir>/src"]"#),
        "{warn:?}"
    );
    assert!(
        warn.declaration_path.ends_with("base-roots-assign.cjs"),
        "{warn:?}"
    );

    let shadowed = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./param-shadow-nested.cjs"); module.exports = make("./setup/b.js");"#,
    );
    assert!(
        shadowed
            .vitest_setup
            .iter()
            .all(|s| s.specifier.as_deref() != Some("./setup/a.js")),
        "{:?}",
        shadowed.vitest_setup
    );
    assert!(
        shadowed
            .vitest_setup
            .iter()
            .any(|s| s.dynamic_expression.is_some()),
        "{:?}",
        shadowed.vitest_setup
    );

    let post_write = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./factory-post-write.cjs"); module.exports = make();"#,
    );
    assert!(
        post_write
            .vitest_setup
            .iter()
            .any(|s| s.specifier.as_deref() == Some("./setup/a.js")),
        "{:?}",
        post_write.vitest_setup
    );

    let replaced = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./factory-replace-setup.cjs"); module.exports = { setupFiles: ["./setup/a.js"], ...make() };"#,
    );
    assert!(
        replaced
            .vitest_setup
            .iter()
            .all(|s| s.specifier.as_deref() != Some("./setup/a.js")),
        "{:?}",
        replaced.vitest_setup
    );
    assert!(
        replaced
            .vitest_setup
            .iter()
            .any(|s| s.specifier.as_deref() == Some("./setup/b.js")),
        "{:?}",
        replaced.vitest_setup
    );
}

#[test]
fn covers_default_param_base_object_assign_and_mapper_together() {
    let combined = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./combined-default-assign-mapper.cjs"); module.exports = make();"#,
    );
    assert!(
        combined
            .vitest_setup
            .iter()
            .any(|s| s.specifier.as_deref() == Some("./setup/a.js")),
        "missing default param setup: {:?}",
        combined.vitest_setup
    );
    assert!(
        combined
            .vitest_setup
            .iter()
            .any(|s| s.specifier.as_deref() == Some("./setup/b.js")),
        "missing base Object.assign setup: {:?}",
        combined.vitest_setup
    );
    assert!(
        combined
            .module_name_mapper
            .iter()
            .any(|m| m.pattern == "^alias$"
                && m.replacements.iter().any(|r| r.ends_with("setup/c.js"))),
        "missing #11168 path.join mapper: {:?}",
        combined.module_name_mapper
    );
}

#[test]
fn covers_write_order_spread_helper_and_fallback_arg_union() {
    let over = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./base-write-overridden.cjs"); module.exports = make({ setupFiles: ["./setup/b.js"], moduleNameMapper: { "^b$": "<rootDir>/setup/b.js" } });"#,
    );
    assert!(over
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/b.js")));
    assert!(over
        .vitest_setup
        .iter()
        .all(|s| s.specifier.as_deref() != Some("./setup/a.js")));
    assert_eq!(over.module_name_mapper.len(), 1);
    assert_eq!(over.module_name_mapper[0].pattern, "^b$");

    let over_assign = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./base-write-assign-overridden.cjs"); module.exports = make({ setupFiles: ["./setup/b.js"] });"#,
    );
    assert!(over_assign
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/b.js")));
    assert!(over_assign
        .vitest_setup
        .iter()
        .all(|s| s.specifier.as_deref() != Some("./setup/a.js")));

    let helper = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./spread-helper-call.cjs"); module.exports = make();"#,
    );
    assert!(helper
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/c.js")));
    assert!(helper
        .vitest_setup
        .iter()
        .all(|s| s.dynamic_expression.is_none()));

    let union = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./unreadable-factory.cjs"); module.exports = make({ setupFiles: ["./setup/a.js"] }, { setupFiles: ["./setup/b.js"] });"#,
    );
    assert!(union
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));
    assert!(union
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/b.js")));

    let mapper = parse_fixture(
        "jest.config.cjs",
        r#"module.exports = { moduleNameMapper: makeMapper({ "^alias$": "<rootDir>/old.js" }) };"#,
    );
    assert!(
        matches!(
            mapper.runtime_aliases,
            no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases::Unknown
        ),
        "expected RuntimeAliases::Unknown for unknown mapper call: {:?}",
        mapper.runtime_aliases
    );
    assert!(
        mapper.module_name_mapper.is_empty(),
        "must not silently read mapper call argument: {:?}",
        mapper.module_name_mapper
    );
}
