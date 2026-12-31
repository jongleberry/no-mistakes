// no-mistakes-disable-file test-correspondence: covers imported Jest factory assign, default, star, and namespace shapes
use super::parse_fixture;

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
