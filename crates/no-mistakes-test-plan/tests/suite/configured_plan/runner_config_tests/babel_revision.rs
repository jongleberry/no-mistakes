use super::{assert_babel_inputs, vitest_setup_args, PathBuf, TestFramework};

#[test]
fn jest_babel_revision_presets() {
    assert_babel_inputs(
        "jest-babel-revision",
        &[
            ("package/babel.config.js", &["package/file.test.js"]),
            ("missing/babel.config.js", &["missing/file.test.js"]),
            ("partial/babel.config.js", &["partial/file.test.js"]),
            ("invalid/babel.config.js", &["invalid/file.test.js"]),
            ("syntax/babel.config.js", &["syntax/file.test.js"]),
        ],
    );
}

#[test]
fn jest_babel_revision_factories() {
    assert_babel_inputs(
        "jest-babel-revision",
        &[
            ("esm.json", &["esm/file.test.js"]),
            ("alias.json", &["alias/file.test.js"]),
            ("default.json", &["default/file.test.js"]),
            ("built.json", &["built/file.test.js"]),
            ("built/babel.config.js", &["built/file.test.js"]),
            ("common.json", &["common/file.test.js"]),
            ("esm/babel.config.js", &[]),
            ("common/babel.config.js", &[]),
            ("opaque.json", &["opaque/file.test.js"]),
            ("opaque/babel.config.js", &["opaque/file.test.js"]),
            ("runtime/babel.config.js", &["runtime/file.test.js"]),
            ("options/babel.config.js", &["options/file.test.js"]),
        ],
    );
}

#[test]
fn jest_babel_revision_spreads() {
    assert_babel_inputs(
        "jest-babel-revision",
        &[
            ("repeat/plugin.js", &["repeat/file.test.js"]),
            ("repeat/other.js", &[]),
            ("branches/plugin.js", &["branches/file.test.js"]),
        ],
    );
}

#[test]
fn jest_babel_revision_warnings() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-babel-revision");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = vitest_setup_args(root.clone(), vec![root.join("branches/plugin.js")]);
    args.framework = Some(TestFramework::Jest);
    let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
    let warned = |path: &str| {
        plan.warnings
            .iter()
            .any(|w| w.file == path && w.message.contains("Babel"))
    };
    for path in [
        "missing/jest.config.js",
        "partial/preset.js",
        "invalid/preset.json",
        "syntax/preset.js",
        "assign/babel.config.js",
        "prepend/babel.config.js",
        "shadow/babel.config.js",
        "push/babel.config.js",
        "options/jest.config.js",
        "runtime/wrapper.js",
        "opaque/factory.js",
    ] {
        assert!(warned(path), "{path} {:?}", plan.warnings);
    }
    assert!(!warned("package/jest.config.js"));
    assert!(!warned("branches/babel.config.js"));
    assert!(!warned("repeat/babel.config.js"));
}
