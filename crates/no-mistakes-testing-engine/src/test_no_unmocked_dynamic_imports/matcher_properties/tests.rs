use super::{
    build_regexes, extract_property_strings, extract_test_property_strings, extract_test_regexes,
};
#[test]
fn extracts_setup_files_and_include_exclude_strings() {
    let source = "export default { coverage: { exclude: ['ignored.mts'] }, test: { include: ['a.test.mts'], exclude: ['b.test.mts'], setupFiles: ['./setup.mts'] } }";
    assert_eq!(
        extract_test_property_strings(source, "setupFiles"),
        vec!["./setup.mts"]
    );
    assert_eq!(
        extract_test_property_strings(source, "include"),
        vec!["a.test.mts"]
    );
    assert_eq!(
        extract_test_property_strings(source, "exclude"),
        vec!["b.test.mts"]
    );
    assert!(extract_test_property_strings(source, "exclude")
        .iter()
        .all(|value| value != "ignored.mts"));
}

#[test]
fn jest_test_regex_is_used_as_include_pattern() {
    let source = "module.exports = { testRegex: ['.*\\\\.spec\\\\.mts$'] }";
    assert_eq!(extract_test_regexes(source), vec![r#".*\\.spec\\.mts$"#]);
}

#[test]
fn jest_test_regex_literal_is_used_as_include_pattern() {
    let source = r#"module.exports = { testRegex: /.*\.test\.mts$/ }"#;
    assert_eq!(extract_test_regexes(source), vec![r#".*\.test\.mts$"#]);
}

#[test]
fn jest_test_regex_literal_accepts_escaped_slashes_and_arrays() {
    let source = r#"module.exports = {
        testRegex: [/stories\/.*\.test\.tsx$/i, /__tests__[/\\].*\.mts$/],
    }"#;
    assert_eq!(
        extract_test_regexes(source),
        vec![r#"stories\/.*\.test\.tsx$"#, r#"__tests__[/\\].*\.mts$"#]
    );
}

#[test]
fn malformed_jest_test_regex_literals_are_ignored() {
    assert!(extract_test_regexes("module.exports = { testRegex: /unterminated").is_empty());
    assert!(extract_test_regexes("module.exports = { testRegex: [/unterminated]").is_empty());
}

#[test]
fn jest_test_match_accepts_bracketed_globs_inside_arrays() {
    let source = r#"module.exports = {
        testMatch: ["**/?(*.)+(spec|test).[jt]s?(x)", "**/__tests__/**/*.mts"],
    }"#;
    assert_eq!(
        extract_property_strings(source, "testMatch"),
        vec!["**/?(*.)+(spec|test).[jt]s?(x)", "**/__tests__/**/*.mts"]
    );
}

#[test]
fn property_string_parser_handles_single_and_malformed_strings() {
    assert_eq!(
        extract_property_strings(
            "module.exports = { testMatch: '**/*.test.ts' }",
            "testMatch"
        ),
        vec!["**/*.test.ts"]
    );
    assert!(
        extract_property_strings("module.exports = { testMatch: \"unterminated", "testMatch")
            .is_empty()
    );
    assert!(extract_property_strings(
        "module.exports = { testMatch: [\"unterminated] }",
        "testMatch"
    )
    .is_empty());
}

#[test]
fn invalid_regex_patterns_return_error() {
    assert!(build_regexes(&["(".to_string()]).is_err());
}

#[test]
fn test_block_parser_ignores_braces_inside_quoted_strings() {
    let source = r#"export default {
        test: {
            nested: { label: "inner" },
            include: ["tests/quoted.test.mts"],
            exclude: ['tests/ignored.test.mts'],
            name: 'escaped \\ backslash',
            title: `template } brace`,
        },
        include: ['outside.test.mts'],
    }"#;
    assert_eq!(
        extract_test_property_strings(source, "include"),
        vec!["tests/quoted.test.mts"]
    );
    assert_eq!(
        extract_test_property_strings(source, "exclude"),
        vec!["tests/ignored.test.mts"]
    );
}

#[test]
fn malformed_test_block_returns_no_properties() {
    let source = "export default { test: { include: ['a.test.mts']";
    assert!(extract_test_property_strings(source, "include").is_empty());
}
