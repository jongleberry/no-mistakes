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

#[test]
fn jest_babel_revision_inputs_mutation_forms() {
    let cases = [
        "reassign",
        "compound",
        "logical",
        "destructure",
        "push",
        "unshift",
        "splice",
        "nested",
        "assign",
        "property",
        "reflect",
        "alias",
        "index",
        "delete",
        "update",
        "callback",
        "helper",
        "indirect",
        "exported",
        "dynamic",
    ];
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-babel-inputs");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for plugin in ["extra.js", "initial.js"] {
        let changes = cases
            .iter()
            .map(|case| root.join(case).join(plugin))
            .collect();
        let mut args = vitest_setup_args(root.clone(), changes);
        args.framework = Some(TestFramework::Jest);
        let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
        for case in cases {
            let selected = plan
                .selected_tests
                .iter()
                .any(|test| test.test_file == format!("{case}/file.test.js"));
            let warned = plan.warnings.iter().any(|w| {
                w.file == format!("{case}/babel.config.js") && w.message.contains("Babel")
            });
            assert!(
                selected || (plugin == "extra.js" && warned),
                "{case}/{plugin}"
            );
        }
    }
}

#[test]
fn jest_babel_revision_inputs_preset_tree() {
    let tests = &["preset/file.test.js"][..];
    assert_babel_inputs(
        "jest-babel-inputs",
        &[
            ("preset/presets/plugin.js", tests),
            ("preset/presets/environment.js", tests),
            ("preset/presets/override.js", tests),
            ("preset/presets/inner/base.js", tests),
            ("preset/presets/inner/nested.js", tests),
        ],
    );
}

#[test]
fn jest_babel_revision_inputs_transformer_packages() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-babel-inputs");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let cases = [
        "swc",
        "ts",
        "named",
        "namespace",
        "forward",
        "common",
        "unknown",
        "bare",
        "babel",
        "unrelated",
    ];
    let changes = cases
        .iter()
        .map(|case| root.join(case).join("babel.config.js"))
        .collect();
    let mut args = vitest_setup_args(root, changes);
    args.framework = Some(TestFramework::Jest);
    let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
    for case in cases {
        let selected = plan
            .selected_tests
            .iter()
            .any(|test| test.test_file == format!("{case}/file.test.js"));
        let warned = plan
            .warnings
            .iter()
            .any(|w| w.file.starts_with(&format!("{case}/")) && w.message.contains("Babel"));
        assert_eq!(
            selected,
            matches!(case, "unknown" | "bare" | "babel" | "unrelated"),
            "{case}"
        );
        assert_eq!(warned, matches!(case, "unknown" | "bare"), "{case}");
    }
}
