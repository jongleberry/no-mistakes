// no-mistakes-disable-file test-correspondence: covers imported Jest factory re-export, export, eval, and member-call paths
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::Framework;
use std::path::{Path, PathBuf};

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-factory-coverage")
        .canonicalize()
        .unwrap()
}

fn parse_fixture(raw: &str, source: &str) -> crate::integration_tests::types::ConfigProject {
    let root = fixture_root();
    let files: crate::fx::PathSet = [
        "default-reexport.mjs",
        "default-real.mjs",
        "cjs-reexport-barrel.cjs",
        "cjs-real.cjs",
        "cjs-obj-reexport.cjs",
        "cjs-prop-reexport.cjs",
        "star-barrel.mjs",
        "star-real.mjs",
        "eval-shapes.cjs",
        "cond-assign-base.cjs",
        "named-alias.mjs",
        "method-export.cjs",
        "assign-return.cjs",
        "import-return.cjs",
        "all-fields.cjs",
        "star-ambiguous.mjs",
        "star-dup.mjs",
        "default-import-reexport.mjs",
        "default-var-reexport.mjs",
        "unreadable-factory.cjs",
        "setup/a.js",
        "setup/b.js",
        "setup/c.js",
        "setup/d.js",
        "setup/e.js",
        "setup/ci.js",
    ]
    .into_iter()
    .map(|rel| root.join(rel))
    .collect();
    let catalog = TsConfigCatalog::forced(
        &root,
        TsConfig {
            dir: root.clone(),
            paths: Vec::new(),
            paths_dir: root.clone(),
            base_url: None,
        },
        None,
    );
    let resolver = ScopedImportResolver::from_visible(&catalog, &files);
    let path = root.join(raw);
    let input = ConfigProjectInput {
        root: &root,
        framework: Framework::Jest,
        raw,
        path: &path,
        source,
        config_dir: &root,
        resolver: &resolver,
    };
    super::super::parse_config_input(&input, Some(&files))
        .unwrap()
        .remove(0)
}

#[test]
fn covers_reexport_export_eval_and_member_call_shapes() {
    let default_re = parse_fixture(
        "jest.config.mjs",
        r#"import make from "./default-reexport.mjs"; export default make({});"#,
    );
    assert!(default_re
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));
    let imported = default_re.run_config.unwrap().imported_configs().to_vec();
    assert!(imported.iter().any(|p| p == "default-reexport.mjs"));
    assert!(imported.iter().any(|p| p == "default-real.mjs"));

    for src in [
        r#"const { make } = require("./cjs-reexport-barrel.cjs"); module.exports = make({});"#,
        r#"module.exports = require("./cjs-obj-reexport.cjs").make({});"#,
        r#"const mod = require("./cjs-prop-reexport.cjs"); module.exports = mod.make({});"#,
    ] {
        let project = parse_fixture("jest.config.cjs", src);
        assert!(
            project
                .vitest_setup
                .iter()
                .any(|s| s.specifier.as_deref() == Some("./setup/b.js")),
            "{src}"
        );
    }

    let star = parse_fixture(
        "jest.config.mjs",
        r#"import { make } from "./star-barrel.mjs"; export default make();"#,
    );
    assert!(star
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/c.js")));

    let eval_shapes = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./eval-shapes.cjs"); module.exports = make({ setupFilesAfterEnv: ["./setup/a.js"] });"#,
    );
    assert!(eval_shapes
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/d.js")));
    assert!(eval_shapes
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));

    let eval_site_prop = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./eval-shapes.cjs"); module.exports = make({}, ".");"#,
    );
    assert!(eval_site_prop
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/d.js")));

    let alias = parse_fixture(
        "jest.config.mjs",
        r#"import { make } from "./named-alias.mjs"; export default make({ setupFiles: ["./setup/a.js"] });"#,
    );
    assert!(alias
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));

    let method = parse_fixture(
        "jest.config.cjs",
        r#"const { make } = require("./method-export.cjs"); module.exports = make({ setupFiles: ["./setup/a.js"] });"#,
    );
    assert!(method
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));

    let cond = parse_fixture(
        "jest.config.cjs",
        r#"const base = require("./cond-assign-base.cjs"); module.exports = { ...base };"#,
    );
    assert!(cond
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/e.js")));
    assert!(cond
        .vitest_setup
        .iter()
        .any(|s| s.dynamic_expression.is_some()));

    let destructured_default_import = parse_fixture(
        "jest.config.cjs",
        r#"const { make = () => ({}) } = require("./cjs-real.cjs"); module.exports = make({ setupFilesAfterEnv: ["./setup/a.js"] });"#,
    );
    assert!(destructured_default_import
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/b.js")));
}

#[test]
fn covers_assign_import_return_default_params_and_star_ambiguity() {
    let assign_ret = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./assign-return.cjs"); module.exports = make({ setupFilesAfterEnv: ["./setup/a.js"] });"#,
    );
    assert!(assign_ret
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/d.js")));
    assert!(assign_ret
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));

    let assign_arg = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./assign-return.cjs"); module.exports = make(Object.assign({}, { setupFilesAfterEnv: ["./setup/a.js"] }));"#,
    );
    assert!(assign_arg
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));

    let import_ret = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./import-return.cjs"); module.exports = make();"#,
    );
    assert!(import_ret
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/e.js")));

    let all_fields_default = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./all-fields.cjs"); module.exports = make(undefined);"#,
    );
    assert_eq!(all_fields_default.policy_name.as_deref(), Some("cov"));
    assert!(all_fields_default.declared_deadlines.case.is_some());

    let all_fields_void = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./all-fields.cjs"); module.exports = make(void 0);"#,
    );
    assert_eq!(all_fields_void.policy_name.as_deref(), Some("cov"));

    let ambiguous = parse_fixture(
        "jest.config.mjs",
        r#"import { make } from "./star-ambiguous.mjs"; export default make();"#,
    );
    assert!(ambiguous.vitest_setup.iter().all(|s| s.specifier.is_none()));
    assert!(ambiguous
        .run_config
        .unwrap()
        .imported_configs()
        .iter()
        .any(|p| p == "star-ambiguous.mjs"));

    let default_var = parse_fixture(
        "jest.config.mjs",
        r#"import make from "./default-var-reexport.mjs"; export default make({});"#,
    );
    assert!(default_var
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));

    let spread_fallback = parse_fixture(
        "jest.config.cjs",
        r#"const make = require("./unreadable-factory.cjs"); module.exports = make(...[{ setupFilesAfterEnv: ["./setup/a.js"] }]);"#,
    );
    assert!(spread_fallback
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));

    let ns_call = parse_fixture(
        "jest.config.mjs",
        r#"import * as ns from "./named-alias.mjs"; export default ns.make({ setupFiles: ["./setup/a.js"] });"#,
    );
    assert!(ns_call
        .vitest_setup
        .iter()
        .any(|s| s.specifier.as_deref() == Some("./setup/a.js")));
}
