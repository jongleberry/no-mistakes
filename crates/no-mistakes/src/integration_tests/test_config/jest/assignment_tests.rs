use super::parse_one;
use crate::codebase::test_discovery::compile_project_filter;

const FILES: [&str; 3] = ["src/login.check.ts", "src/login.spec.ts", "src/login.ts"];

fn tests(source: &str) -> Vec<&'static str> {
    let filter = compile_project_filter(&parse_one("jest.config.ts", source, &FILES)).unwrap();
    FILES
        .into_iter()
        .filter(|file| filter.is_match(file))
        .collect()
}

#[test]
fn a_matcher_assigned_to_the_exported_config_is_read() {
    for source in [
        r#"const config = {}; config.testMatch = ["**/*.check.ts"]; module.exports = config;"#,
        r#"const config = {}; config["testMatch"] = ["**/*.check.ts"]; export default config;"#,
        r#"const config = {}; export default config; config.testMatch = ["**/*.check.ts"];"#,
        r#"const config = {}; (config as any).testMatch = ["**/*.check.ts"]; export default config as Config;"#,
        r#"const config = {}; config.testMatch = ["**/*.check.ts"]; export default defineConfig(config);"#,
        r#"const config = {}; config.testMatch = ["**/*.check.ts"]; module.exports = async () => config;"#,
        r#"const base = {}; const config = base; base.testMatch = ["**/*.check.ts"]; export default config;"#,
        r#"const patterns = ["**/*.check.ts"]; module.exports = {}; module.exports.testMatch = patterns;"#,
        r"module.exports = {}; module.exports.testRegex = /\.check\.ts$/;",
    ] {
        assert_eq!(tests(source), ["src/login.check.ts"], "{source}");
    }
}

#[test]
fn an_assigned_matcher_is_added_to_the_one_in_the_object() {
    let source = r#"const config = { testMatch: ["**/*.spec.ts"] }; config.testMatch = ["**/*.check.ts"]; export default config;"#;

    assert_eq!(tests(source), ["src/login.check.ts", "src/login.spec.ts"]);
}

#[test]
fn an_assignment_that_is_not_certain_selects_every_file() {
    use crate::codebase::test_discovery::{runner_candidate_filter, TestRunner};
    for source in [
        r#"const config = {}; if (process.env.CI) config.testMatch = ["**/*.check.ts"]; export default config;"#,
        r#"const config = {}; config.testMatch = readPatterns(); export default config;"#,
        r#"const config = {}; config.testRegex ??= "check"; export default config;"#,
        r#"const config = {}; config[key] = ["**/*.check.ts"]; export default config;"#,
        r#"const web = {}; web.testMatch = ["**/*.check.ts"]; export default { projects: [web] };"#,
    ] {
        let project = parse_one("jest.config.ts", source, &FILES);
        let plan_filter = runner_candidate_filter(TestRunner::Jest, &project).unwrap();
        let planned: Vec<_> = FILES
            .into_iter()
            .filter(|f| plan_filter.is_match(f))
            .collect();
        assert_eq!(planned, FILES, "plan filter: {source}");
        let check_filter = compile_project_filter(&project).unwrap();
        assert!(
            !check_filter.is_match("src/login.ts"),
            "check filter must not treat production file as test: {source}"
        );
    }
}

#[test]
fn other_assignments_leave_the_config_as_written() {
    for source in [
        r#"const config = { testMatch: ["**/*.check.ts"] }; config.verbose = true; export default config;"#,
        r#"const config = { testMatch: ["**/*.check.ts"] }; other[key] = 1; export default config;"#,
    ] {
        assert_eq!(tests(source), ["src/login.check.ts"], "{source}");
    }
}

#[test]
fn assigned_setup_files_are_added_and_the_read_root_dir_stays() {
    let project = parse_one(
        "config/jest.config.ts",
        r#"const config = { rootDir: "web", setupFiles: ["./old.ts"] };
config.rootDir = process.env.ROOT;
config.setupFiles = ["<rootDir>/setup.ts"];
export default config;"#,
        &["web/setup.ts", "web/login.test.ts"],
    );

    assert_eq!(project.scope.as_deref(), Some("web"));
    let setups = project
        .vitest_setup
        .iter()
        .map(|setup| setup.specifier.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(setups, [Some("./old.ts"), Some("./setup.ts")]);
}

#[test]
fn a_setup_file_that_may_be_assigned_is_kept_as_unread() {
    let project = parse_one(
        "jest.config.ts",
        r#"const config = { setupFiles: ["./setup.ts"] };
if (process.env.CI) config.setupFiles = ["./ci.ts"];
export default config;"#,
        &["setup.ts", "ci.ts"],
    );

    let setups = project
        .vitest_setup
        .iter()
        .map(|setup| {
            (
                setup.specifier.as_deref(),
                setup.dynamic_expression.as_deref(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        setups,
        [(Some("./setup.ts"), None), (None, Some(r#"["./ci.ts"]"#))]
    );
}

#[test]
fn object_assign_dynamic_argument_marks_config_partly_read_and_unread() {
    let project = parse_one(
        "jest.config.cjs",
        r#"module.exports = Object.assign({}, getBase(), {
  setupFiles: ["<rootDir>/setup/env.js"],
});"#,
        &["setup/env.js", "src/sum.test.js"],
    );

    assert!(project
        .vitest_setup
        .iter()
        .any(|setup| setup.specifier.as_deref() == Some("./setup/env.js")));
    assert!(project
        .vitest_setup
        .iter()
        .any(|setup| setup.dynamic_expression.as_deref() == Some("getBase()")));
}

#[test]
fn object_assign_covers_nested_spread_and_inline_project_forms() {
    let spread_project = parse_one(
        "jest.config.cjs",
        r#"const base = Object.assign({}, { setupFiles: ["<rootDir>/a.js"] });
module.exports = { ...Object.assign({}, base, ...extra) };"#,
        &["a.js", "a.test.js"],
    );
    assert!(spread_project
        .vitest_setup
        .iter()
        .any(|setup| setup.specifier.as_deref() == Some("./a.js")));
    assert!(spread_project
        .vitest_setup
        .iter()
        .any(|setup| setup.dynamic_expression.is_some()));

    let inline_project = parse_one(
        "jest.config.cjs",
        r#"module.exports = {
  projects: [
    Object.assign({}, { displayName: "unit", setupFiles: ["<rootDir>/u.js"] }),
  ],
};"#,
        &["u.js", "u.test.js"],
    );
    assert_eq!(inline_project.policy_name.as_deref(), Some("unit"));
    assert!(inline_project
        .vitest_setup
        .iter()
        .any(|setup| setup.specifier.as_deref() == Some("./u.js")));
}

#[test]
fn run_config_dedups_imported_and_json_merge_overwrites() {
    use no_mistakes_testing_engine::vitest_project_merge::RunConfig;
    let rc = RunConfig::with_imported(None, vec!["base.cjs".into(), "base.cjs".into()]);
    let rc = RunConfig::with_imported(rc, vec!["base.cjs".into(), "other.cjs".into()]);
    assert_eq!(
        rc.as_ref().unwrap().imported_configs(),
        &["base.cjs", "other.cjs"]
    );
}

#[test]
fn node_modules_factories_are_not_followed() {
    use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
    use crate::integration_tests::project_config::ConfigProjectInput;
    use crate::integration_tests::types::Framework;
    use std::path::Path;

    let root = Path::new("/repo");
    let catalog = TsConfigCatalog::forced(
        root,
        TsConfig {
            dir: root.to_path_buf(),
            paths: Vec::new(),
            paths_dir: root.to_path_buf(),
            base_url: None,
        },
        None,
    );
    let path = root.join("jest.config.js");

    for (source, visible, expected_len) in [
        (
            r#"const createJestConfig = require("next/jest")({ dir: "./" }); module.exports = createJestConfig({});"#,
            &["node_modules/next/jest.js", "src/app.test.js"][..],
            1,
        ),
        (
            r#"const { createDefaultPreset } = require("ts-jest"); module.exports = createDefaultPreset({});"#,
            &["node_modules/ts-jest/index.js", "src/app.test.js"][..],
            1,
        ),
        (
            r#"const { getJestProjects } = require("@nx/jest"); module.exports = { projects: getJestProjects() };"#,
            &["node_modules/@nx/jest/index.js", "src/app.test.js"][..],
            0,
        ),
    ] {
        let files: crate::fx::PathSet = visible.iter().map(|rel| root.join(rel)).collect();
        let resolver = ScopedImportResolver::from_visible(&catalog, &files);
        let input = ConfigProjectInput {
            root,
            framework: Framework::Jest,
            raw: "jest.config.js",
            path: &path,
            source,
            config_dir: root,
            resolver: &resolver,
        };
        let projects = super::parse_config_input(&input, Some(&files)).unwrap();
        assert_eq!(projects.len(), expected_len, "{source}");
        for project in projects {
            let imported = project
                .run_config
                .as_ref()
                .map(|rc| rc.imported_configs().to_vec())
                .unwrap_or_default();
            assert!(
                imported.is_empty(),
                "node_modules factory should not be tracked as imported config: {source} -> {imported:?}"
            );
        }
    }
}
