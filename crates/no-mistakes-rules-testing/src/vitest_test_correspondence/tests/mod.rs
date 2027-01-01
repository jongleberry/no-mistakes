use super::helpers::stem_and_dir;
use super::*;
use crate::test_support::{discover_files, load_rule_options, test_case_path};
use std::path::{Path, PathBuf};

fn opts_from_yaml(yaml: &str) -> Options {
    serde_yaml::from_str(yaml).unwrap()
}

fn fixture_root(subpath: &str) -> PathBuf {
    test_case_path("rules/vitest-test-correspondence/fixture").join(subpath)
}

fn check_fixture(root: &Path, opts: &Options) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root);
    scan(root, opts, &files)
}

fn check_saved_config(root: &Path) -> Result<Vec<RuleFinding>> {
    let opts: Options = load_rule_options(&root.join(".no-mistakes.yml"), RULE_ID)?;
    check_fixture(root, &opts)
}

#[test]
fn pass_fixture_has_no_findings() {
    let findings = check_saved_config(&fixture_root("pass")).unwrap();
    assert!(
        findings.is_empty(),
        "expected no findings, got: {findings:?}"
    );
}

#[test]
fn fail_fixture_has_findings() {
    let findings = check_saved_config(&fixture_root("fail")).unwrap();
    assert!(
        !findings.is_empty(),
        "expected findings for orphan test file"
    );
}

#[test]
fn test_to_source_direction_fixture_ignores_untested_sources() {
    let root = fixture_root("test-to-source-pass");
    let opts: Options = load_rule_options(&root.join(".no-mistakes.yml"), RULE_ID).unwrap();
    let files = vec![
        root.join("backend/modules/format/index.mts"),
        root.join("backend/modules/format/index.test.mts"),
        root.join("backend/modules/untested/index.mts"),
    ];
    let findings = scan(&root, &opts, &files).unwrap();
    assert!(
        findings.is_empty(),
        "test-to-source mode should ignore source files without tests: {findings:?}"
    );
}

#[test]
fn test_to_source_direction_fixture_reports_orphan_tests() {
    let root = fixture_root("test-to-source-fail");
    let opts: Options = load_rule_options(&root.join(".no-mistakes.yml"), RULE_ID).unwrap();
    let files = vec![root.join("backend/modules/orphan/index.test.mts")];
    let findings = scan(&root, &opts, &files).unwrap();
    assert_eq!(findings.len(), 1, "expected one finding, got: {findings:?}");
    assert!(
        findings[0].message.contains("no corresponding source file"),
        "{}",
        findings[0].message
    );
}

#[test]
fn source_to_test_direction_fixture_ignores_orphan_tests() {
    let root = fixture_root("source-to-test-pass");
    let opts: Options = load_rule_options(&root.join(".no-mistakes.yml"), RULE_ID).unwrap();
    let files = vec![root.join("backend/modules/orphan/index.test.mts")];
    let findings = scan(&root, &opts, &files).unwrap();
    assert!(
        findings.is_empty(),
        "source-to-test mode should ignore tests without sources: {findings:?}"
    );
}

#[test]
fn source_to_test_direction_fixture_reports_untested_sources() {
    let root = fixture_root("source-to-test-fail");
    let opts: Options = load_rule_options(&root.join(".no-mistakes.yml"), RULE_ID).unwrap();
    let files = vec![root.join("backend/modules/untested/index.mts")];
    let findings = scan(&root, &opts, &files).unwrap();
    assert_eq!(findings.len(), 1, "expected one finding, got: {findings:?}");
    assert!(
        findings[0].message.contains("no corresponding test file"),
        "{}",
        findings[0].message
    );
}

#[test]
fn test_to_source_direction_ignores_duplicate_test_stems() {
    let root = fixture_root("duplicate-stem");
    let opts = opts_from_yaml(
        "{scopes: [backend], testExtensions: [\".test.ts\", \".test.tsx\"], testsDir: __tests__, direction: test-to-source}",
    );
    let findings = check_fixture(&root, &opts).unwrap();
    assert!(
        findings.is_empty(),
        "test-to-source mode reports orphan tests only: {findings:?}"
    );
}

#[test]
fn tsx_source_with_ts_test_extension_fixture_has_findings() {
    let findings = check_saved_config(&fixture_root("tsx-source-missing-test")).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "backend/components/widget.tsx");
    assert!(findings[0].message.contains("no corresponding test file"));
}

#[test]
fn declaration_files_fixture_has_no_findings() {
    let findings = check_saved_config(&fixture_root("declarations-pass")).unwrap();
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn test_file_with_corresponding_source_passes() {
    let root = fixture_root("corresponding-mts");
    let opts =
        opts_from_yaml("{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__}");
    let findings = check_fixture(&root, &opts).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn test_file_without_source_fails() {
    let root = fixture_root("orphan-test-mts");
    let opts =
        opts_from_yaml("{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__}");
    let findings = check_fixture(&root, &opts).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("no corresponding source file"));
}

#[test]
fn test_file_in_tests_dir_is_exempt() {
    let root = fixture_root("tests-dir-exempt");
    let opts =
        opts_from_yaml("{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__}");
    let findings = check_fixture(&root, &opts).unwrap();
    assert!(findings.is_empty(), "tests dir files should be exempt");
}

#[test]
fn out_of_scope_test_file_is_ignored() {
    let root = fixture_root("out-of-scope");
    let opts =
        opts_from_yaml("{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__}");
    let findings = check_fixture(&root, &opts).unwrap();
    assert!(findings.is_empty(), "out-of-scope files should be ignored");
}

#[test]
fn scan_with_single_file_works() {
    let root = fixture_root("orphan-test-mts");
    let test_file = root.join("backend/mod/index.test.mts");
    let opts =
        opts_from_yaml("{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__}");
    let findings = scan(&root, &opts, &[test_file]).unwrap();
    assert_eq!(findings.len(), 1);
}

#[test]
fn ts_tsx_test_file_candidates() {
    let candidates = source_candidates("src/mod", "widget", ".test.ts");
    assert!(candidates.contains(&"src/mod/widget.ts".to_string()));
    assert!(candidates.contains(&"src/mod/widget.tsx".to_string()));
    assert!(candidates.contains(&"src/mod/index.ts".to_string()));
    assert!(candidates.contains(&"src/mod/index.tsx".to_string()));
}

#[test]
fn duplicate_group_can_collapse_first_dot_segment() {
    let root = fixture_root("duplicate-first-dot");
    let opts = opts_from_yaml(
        "{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__, duplicateStemGroup: first-dot-segment}",
    );
    let files = vec![
        root.join("backend/modules/report/index.mts"),
        root.join("backend/modules/report/index.test.mts"),
        root.join("backend/modules/report/index.edge.test.mts"),
    ];
    let findings = scan(&root, &opts, &files).unwrap();

    assert_eq!(
        findings.len(),
        2,
        "expected duplicate findings: {findings:?}"
    );
    assert!(findings
        .iter()
        .all(|finding| finding.message.contains("duplicate-stem")));
}

#[test]
fn source_candidates_empty_dir_has_no_slash_prefix() {
    let candidates = source_candidates("", "widget", ".test.ts");
    assert!(candidates.contains(&"widget.ts".to_string()));
    assert!(candidates.contains(&"widget.tsx".to_string()));
    assert!(candidates.contains(&"index.ts".to_string()));
    assert!(candidates.contains(&"index.tsx".to_string()));
    assert!(candidates.iter().all(|c| !c.starts_with('/')));
}

#[test]
fn stem_and_dir_no_slash_returns_empty_dir() {
    let (dir, base) = stem_and_dir("index.test.mts", ".test.mts");
    assert_eq!(dir, "");
    assert_eq!(base, "index");
}

#[test]
fn default_test_extensions_and_tests_dir_used_when_empty() {
    let root = fixture_root("default-extensions");
    let opts = opts_from_yaml("{scopes: [backend]}");
    let findings = check_fixture(&root, &opts).unwrap();
    assert!(
        findings.is_empty(),
        "test with matching source should pass with default extensions"
    );
}

#[test]
fn duplicate_stem_test_files_are_flagged() {
    let root = fixture_root("duplicate-stem");
    let opts = opts_from_yaml(
        "{scopes: [backend], testExtensions: [\".test.ts\", \".test.tsx\"], testsDir: __tests__}",
    );
    let findings = check_fixture(&root, &opts).unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("duplicate-stem")),
        "duplicate stem test files should be flagged: {findings:?}"
    );
}

#[test]
fn source_candidates_js_extension() {
    let candidates = source_candidates("src", "utils", ".test.js");
    assert!(candidates.contains(&"src/utils.js".to_string()));
    assert!(candidates.contains(&"src/utils.jsx".to_string()));
    assert!(candidates.contains(&"src/index.js".to_string()));
    assert!(candidates.contains(&"src/index.jsx".to_string()));
}

#[test]
fn source_candidates_jsx_extension() {
    let candidates = source_candidates("", "comp", ".test.jsx");
    assert!(candidates.contains(&"comp.js".to_string()));
    assert!(candidates.contains(&"comp.jsx".to_string()));
}

#[test]
fn source_candidates_mjs_extension() {
    let candidates = source_candidates("src", "utils", ".test.mjs");
    assert!(candidates.contains(&"src/utils.mjs".to_string()));
    assert!(candidates.contains(&"src/index.mjs".to_string()));
    assert!(!candidates.iter().any(|c| c.ends_with(".ts")));
    assert!(!candidates.iter().any(|c| c.ends_with(".tsx")));
}

#[test]
fn source_candidates_cjs_extension() {
    let candidates = source_candidates("src", "utils", ".test.cjs");
    assert!(candidates.contains(&"src/utils.cjs".to_string()));
    assert!(candidates.contains(&"src/index.cjs".to_string()));
    assert!(!candidates.iter().any(|c| c.ends_with(".ts")));
}

#[test]
fn source_file_without_test_fails() {
    let root = fixture_root("source-without-test");
    let opts =
        opts_from_yaml("{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__}");
    let findings = check_fixture(&root, &opts).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("no corresponding test file"));
}

#[test]
fn non_source_extension_file_ignored_in_inverse_check() {
    let root = fixture_root("ignore-json");
    let opts =
        opts_from_yaml("{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: __tests__}");
    let files = vec![
        root.join("backend/mod/config.json"),
        root.join("backend/mod/index.mts"),
        root.join("backend/mod/index.test.mts"),
    ];
    let findings = scan(&root, &opts, &files).unwrap();
    assert!(
        findings.is_empty(),
        "json file should be ignored in inverse check; everything else passes"
    );
}

#[test]
fn root_level_source_file_without_test_fails() {
    let root = fixture_root("root-level-source");
    let opts = opts_from_yaml("{testExtensions: [\".test.ts\"], testsDir: __tests__}");
    let files = vec![root.join("root-module.ts")];
    let findings = scan(&root, &opts, &files).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(
        findings[0].message.contains("no corresponding test file"),
        "root-level source without test should fail: {}",
        findings[0].message
    );
}

#[test]
fn stem_suffix_strip_pass_fixture_has_no_findings() {
    let findings = check_saved_config(&fixture_root("stem-suffix-pass")).unwrap();
    assert!(
        findings.is_empty(),
        "mock.test file with stripped suffix should pass: {findings:?}"
    );
}

#[test]
fn stem_suffix_strip_test_to_source_resolves_mock() {
    let findings = check_saved_config(&fixture_root("stem-suffix-mock-test-to-source")).unwrap();
    assert!(
        findings.is_empty(),
        "page.mock.test.tsx should resolve to page.tsx: {findings:?}"
    );
}

#[test]
fn stem_suffix_strip_source_to_test_finds_suffixed_test() {
    let findings = check_saved_config(&fixture_root("stem-suffix-mock-source-to-test")).unwrap();
    assert!(
        findings.is_empty(),
        "page.tsx should find page.mock.test.tsx: {findings:?}"
    );
}

#[test]
fn stem_suffix_not_matching_base_does_not_crash() {
    let findings = check_saved_config(&fixture_root("stem-suffix-no-match")).unwrap();
    assert!(
        findings.is_empty(),
        "non-matching suffix should not affect normal case: {findings:?}"
    );
}

#[test]
fn stem_suffix_source_to_test_in_tests_dir() {
    let findings = check_saved_config(&fixture_root("stem-suffix-tests-dir")).unwrap();
    assert!(
        findings.is_empty(),
        "page.tsx should find __tests__/page.mock.test.tsx: {findings:?}"
    );
}

#[test]
fn normalized_scopes_match_plain_scope_and_exclude_siblings() {
    let plain = check_saved_config(&fixture_root("scope-plain")).unwrap();
    let plain_files: Vec<&str> = plain.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(plain_files, ["src/orphan.test.ts", "src/untested.ts"]);

    for scenario in ["scope-trailing-slash", "scope-dot-slash"] {
        let findings = check_saved_config(&fixture_root(scenario)).unwrap();
        let files: Vec<&str> = findings.iter().map(|f| f.file.as_str()).collect();
        assert_eq!(files, plain_files, "{scenario}: {findings:?}");
    }

    let clean = check_saved_config(&fixture_root("scope-normalized-clean")).unwrap();
    assert!(
        clean.is_empty(),
        "expected clean normalized scope: {clean:?}"
    );
}

#[test]
fn dot_scope_matches_repo_and_escaping_scope_matches_nothing() {
    let root = fixture_root("scope-normalized-clean");
    for scope in [".", "./"] {
        let opts = opts_from_yaml(&format!(
            "{{scopes: [\"{scope}\"], testExtensions: [\".test.ts\"]}}"
        ));
        let findings = check_fixture(&root, &opts).unwrap();
        let files: Vec<&str> = findings.iter().map(|f| f.file.as_str()).collect();
        assert_eq!(files, ["src-other/untested.ts"], "scope {scope}");
    }

    let opts = opts_from_yaml("{scopes: [\"../outside\"], testExtensions: [\".test.ts\"]}");
    let findings = check_fixture(&root, &opts).unwrap();
    assert!(
        findings.is_empty(),
        "escaping scope must not widen to repository: {findings:?}"
    );
    let empty_opts = opts_from_yaml("{scopes: [\"\"], testExtensions: [\".test.ts\"]}");
    let empty_findings = check_fixture(&root, &empty_opts).unwrap();
    assert!(
        empty_findings.is_empty(),
        "empty scope must not widen to repository: {empty_findings:?}"
    );
    let config_findings = scope_findings(&root, &opts, ".no-mistakes.yml");
    assert_eq!(config_findings.len(), 1);
    assert!(config_findings[0]
        .message
        .contains("escapes the repository"));
    let empty_config_findings = scope_findings(&root, &empty_opts, ".no-mistakes.yml");
    assert_eq!(empty_config_findings.len(), 1);
    assert!(empty_config_findings[0]
        .message
        .contains("empty scope entry"));
}

#[test]
fn tests_dir_normalizes_slashes_and_dot_prefix() {
    let root = fixture_root("tests-dir-normalized");
    for tests_dir in ["tests", "tests/", "./tests", "./tests/"] {
        let opts = opts_from_yaml(&format!(
            "{{scopes: [backend], testExtensions: [\".test.mts\"], testsDir: \"{tests_dir}\"}}"
        ));
        let findings = check_fixture(&root, &opts).unwrap();
        assert!(findings.is_empty(), "testsDir {tests_dir}: {findings:?}");
    }
}

mod stem_suffix_diagnostics;
