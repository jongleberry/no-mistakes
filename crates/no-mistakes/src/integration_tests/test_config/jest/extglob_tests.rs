use super::parse_config_input;
use super::test_match_regex::compile_full_path_regex;
use super::test_match_syntax::{classify_glob_syntax, GlobSyntax};
use crate::codebase::test_discovery::compile_project_filter;
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use crate::integration_tests::project_config::ConfigProjectInput;
use crate::integration_tests::types::{ConfigProject, Framework};
use std::path::Path;

fn parse_with_visible(raw: &str, source: &str, visible: Option<&[&str]>) -> ConfigProject {
    let root = Path::new("/repo");
    let files = visible.map(|items| {
        items
            .iter()
            .map(|rel| root.join(rel))
            .collect::<crate::fx::PathSet>()
    });
    let empty = crate::fx::PathSet::default();
    let path = root.join(raw);
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig, None);
    let resolver = ScopedImportResolver::from_visible(&catalog, files.as_ref().unwrap_or(&empty));
    let input = ConfigProjectInput {
        root,
        framework: Framework::Jest,
        raw,
        path: &path,
        source,
        config_dir: root,
        resolver: &resolver,
    };
    parse_config_input(&input, files.as_ref())
        .unwrap()
        .remove(0)
}

#[test]
fn extglob_default_pattern_matches_exact_files_and_respects_roots() {
    let parsed = parse_with_visible(
        "jest.config.js",
        r#"module.exports = {
            roots: ["<rootDir>/src"],
            testMatch: ["**/?(*.)+(spec|test).[jt]s?(x)"]
        };"#,
        Some(&[
            "src/app.spec.js",
            "src/util.test.tsx",
            "src/test.ts",
            "src/helper.js",
            "other/outside.spec.js",
        ]),
    );
    assert!(parsed.matcher_warnings.is_empty());
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.spec.js"));
    assert!(filter.is_match("src/util.test.tsx"));
    assert!(filter.is_match("src/test.ts"));
    assert!(!filter.is_match("src/helper.js"));
    assert!(!filter.is_match("other/outside.spec.js"));
}

#[test]
fn dynamic_positive_test_match_widens_to_roots_without_dropping_specs() {
    let parsed = parse_with_visible(
        "jest.config.js",
        r#"module.exports = {
            roots: ["<rootDir>/src"],
            testMatch: ["**/*.test.js", ...extraPatterns]
        };"#,
        Some(&[
            "src/app.test.js",
            "src/feature.spec.js",
            "other/out.spec.js",
        ]),
    );
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(filter.is_match("src/feature.spec.js"));
    assert!(!filter.is_match("other/out.spec.js"));

    let dynamic_only = parse_with_visible(
        "jest.config.js",
        r#"module.exports = {
            roots: ["<rootDir>/src"],
            testMatch: [getPattern()]
        };"#,
        Some(&[
            "src/feature.spec.js",
            "src/custom.check.js",
            "other/out.spec.js",
        ]),
    );
    let dynamic_filter = compile_project_filter(&dynamic_only).unwrap();
    assert!(dynamic_filter.is_match("src/feature.spec.js"));
    assert!(dynamic_filter.is_match("src/custom.check.js"));
    assert!(!dynamic_filter.is_match("other/out.spec.js"));
}

#[test]
fn unsupported_positive_extglob_and_missing_visible_files_widen_with_warning() {
    let parsed = parse_with_visible(
        "jest.config.js",
        r#"module.exports = {
            roots: ["<rootDir>/src"],
            testMatch: ["**/src/!(ignore).test.js"]
        };"#,
        Some(&["src/app.test.js", "src/helper.js", "other/out.test.js"]),
    );
    assert_eq!(parsed.matcher_warnings.len(), 1);
    assert_eq!(parsed.matcher_warnings[0].property, "testMatch");
    let filter = compile_project_filter(&parsed).unwrap();
    assert!(filter.is_match("src/app.test.js"));
    assert!(filter.is_match("src/helper.js"));
    assert!(!filter.is_match("other/out.test.js"));

    let no_visible = parse_with_visible(
        "jest.config.js",
        r#"module.exports = { testMatch: ["**/?(*.)+(spec|test).js"] };"#,
        None,
    );
    assert_eq!(no_visible.matcher_warnings.len(), 1);
    assert!(no_visible.include.iter().any(|g| g == "**/*"));
}

#[test]
fn extglob_syntax_classification_and_regex_compilation_cover_edge_cases() {
    assert_eq!(classify_glob_syntax(""), GlobSyntax::Unsupported);
    assert_eq!(
        classify_glob_syntax("src//a.test.js"),
        GlobSyntax::Unsupported
    );
    assert_eq!(
        classify_glob_syntax("**/src/(app).test.js"),
        GlobSyntax::Unsupported
    );
    assert_eq!(
        classify_glob_syntax("**/src/(a|).test.js"),
        GlobSyntax::Unsupported
    );
    assert_eq!(
        classify_glob_syntax("**/src/?(**).js"),
        GlobSyntax::Unsupported
    );
    assert_eq!(
        classify_glob_syntax("**/src/?(a+(b)).js"),
        GlobSyntax::Unsupported
    );
    assert_eq!(
        classify_glob_syntax("**/src/{a*,b?}.@(spec|test).js"),
        GlobSyntax::Extglob
    );

    let root = Path::new("/repo");
    let combo = compile_full_path_regex(root, false, "**/src/{a*,b?}.@(spec|test).js").unwrap();
    assert!(combo.is_match("repo/src/alpha.spec.js"));
    assert!(combo.is_match("repo/src/b1.test.js"));
    assert!(!combo.is_match("repo/src/c1.test.js"));

    let globstar_only = compile_full_path_regex(root, false, "**").unwrap();
    assert!(globstar_only.is_match("repo/anything.js"));

    let trailing = compile_full_path_regex(root, false, "**/**/src/t?.@(spec|test)/**").unwrap();
    assert!(trailing.is_match("repo/src/t1.spec/x.js"));
    assert!(!trailing.is_match("repo/src/t1.spec"));

    let root_only = compile_full_path_regex(root, false, "<rootDir>").unwrap();
    assert!(root_only.is_match("repo"));

    let fs_root =
        compile_full_path_regex(Path::new("/"), false, "<rootDir>/a.@(spec|test).js").unwrap();
    assert!(fs_root.is_match("a.spec.js"));
}
