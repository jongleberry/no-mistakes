use super::*;
use std::path::PathBuf;

fn written_ci(name: &str) -> (PathBuf, PathBuf) {
    let root = super::case_root(name);
    let path = root.join(".github/workflows/ci.yml");
    (root, path)
}

fn scan_written(name: &str, defer_suppression: bool) -> Vec<RuleFinding> {
    let (root, path) = written_ci(name);
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    let opts = compile_options(serde_yaml::from_str(OPTIONS).unwrap());
    scan::check_file(&root, &path, &opts, &sources, defer_suppression)
        .unwrap()
        .findings
}

fn check_written(name: &str, defer_suppression: bool) -> Vec<RuleFinding> {
    let (root, path) = written_ci(name);
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    check_with_files_and_sources(
        &root,
        &config(OPTIONS),
        std::slice::from_ref(&path),
        &sources,
        defer_suppression,
    )
    .unwrap()
}

#[test]
fn disable_file_comment_is_kept_when_deferred() {
    let suppressed = scan_written("disabled-third-party", false);
    assert!(suppressed.is_empty(), "{suppressed:?}");
    let deferred = scan_written("disabled-third-party", true);
    assert_eq!(deferred.len(), 1, "{deferred:?}");
    assert!(check_written("disabled-third-party", false).is_empty());
    assert_eq!(check_written("disabled-third-party", true).len(), 1);
}

#[test]
fn disable_next_line_on_uses_is_kept_when_deferred() {
    let source = std::fs::read_to_string(
        super::case_root("disable-next-line").join(".github/workflows/ci.yml"),
    )
    .unwrap();
    let suppressed = scan_written("disable-next-line", false);
    assert!(suppressed.is_empty(), "{suppressed:?}");
    let deferred = scan_written("disable-next-line", true);
    assert_eq!(deferred.len(), 1, "{deferred:?}");
    let expected = source
        .lines()
        .position(|line| line.contains("uses:"))
        .map(|index| index + 1)
        .unwrap();
    assert_eq!(deferred[0].line, expected);
}