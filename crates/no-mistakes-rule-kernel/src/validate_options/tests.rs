use super::{
    compile_globs, format_invalid_option, includes, invalid, nonblank, option, repository_glob,
};

#[test]
fn invalid_formats_the_full_option_path() {
    let error = invalid(
        "example-rule",
        option("entries").index(2).key("name"),
        "must be nonblank",
    );
    assert_eq!(
        error.to_string(),
        "invalid options for rule `example-rule` at options.entries[2].name: must be nonblank"
    );
}

#[test]
fn nonblank_accepts_text_and_rejects_whitespace() {
    nonblank("example-rule", option("name"), " value ").unwrap();
    let error = nonblank("example-rule", option("name"), " \t ").unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid options for rule `example-rule` at options.name: must be nonblank"
    );
}

#[test]
fn repository_globs_compile_after_trimming_current_directory_prefixes() {
    let glob = repository_glob("././src/**/*.rs").unwrap();
    assert!(glob.compile_matcher().is_match("src/lib.rs"));

    let globs = compile_globs(["./src/**/*.rs"].into_iter()).unwrap();
    assert!(globs.is_match("src/lib.rs"));
    assert!(compile_globs(std::iter::empty()).unwrap().is_empty());
}

#[test]
fn includes_report_the_rule_and_indexed_option_path() {
    let error = includes("example-rule", &["[unclosed".to_string()]).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("invalid options for rule `example-rule` at options.include[0]: "),
        "{error}"
    );
    includes("example-rule", &["./src/**".to_string()]).unwrap();
}

#[test]
fn invalid_option_values_name_the_rule_option_and_expected_shape() {
    assert_eq!(
        format_invalid_option("example-rule", "mode", "sometimes", "\"always\" or \"never\""),
        "Rule `example-rule` has invalid value \"sometimes\" for `options.mode`. Expected \"always\" or \"never\"."
    );
}
