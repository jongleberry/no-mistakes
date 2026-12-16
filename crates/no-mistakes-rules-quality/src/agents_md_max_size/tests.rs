use super::*;

fn case_root(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/agents-md-max-size")
        .join(name)
}

fn check_file(
    path: &std::path::Path,
    root: &std::path::Path,
    max_lines: usize,
    max_chars: usize,
) -> Vec<RuleFinding> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    check_content_with_deferred_suppression(path, root, max_lines, max_chars, &content, false)
}

#[test]
fn count_lines_empty() {
    assert_eq!(count_lines(""), 0);
}

#[test]
fn count_lines_single_no_newline() {
    assert_eq!(count_lines("hello"), 1);
}

#[test]
fn count_lines_with_trailing_newline() {
    assert_eq!(count_lines("a\nb\n"), 2);
}

#[test]
fn count_lines_no_trailing_newline() {
    assert_eq!(count_lines("a\nb"), 2);
}

#[test]
fn count_lines_multibyte() {
    assert_eq!(count_lines("héllo\nwörld\n"), 2);
}

#[test]
fn check_file_passes_within_limits() {
    let root = case_root("check-file-passes-within-limits");
    let path = root.join("AGENTS.md");
    let findings = check_file(&path, &root, 10, 1000);
    assert!(findings.is_empty());
}

#[test]
fn check_file_fails_line_count() {
    let root = case_root("check-file-fails-line-count");
    let path = root.join("AGENTS.md");
    let findings = check_file(&path, &root, 2, 10000);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("3 lines"));
}

#[test]
fn check_file_fails_char_count() {
    let root = case_root("check-file-fails-char-count");
    let path = root.join("CLAUDE.md");
    let findings = check_file(&path, &root, 100, 5);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("characters"));
    assert!(findings[0].message.contains("bytes"));
    assert!(findings[0].message.contains("over"));
}

#[test]
fn check_file_fails_both() {
    let root = case_root("check-file-fails-both");
    let path = root.join("AGENTS.md");
    let findings = check_file(&path, &root, 1, 1);
    assert_eq!(findings.len(), 2);
}

#[test]
fn check_file_respects_disable_file_comment() {
    let root = case_root("check-file-respects-disable-file-comment");
    let path = root.join("AGENTS.md");
    let findings = check_file(&path, &root, 2, 10000);
    assert!(findings.is_empty());
}

#[test]
fn check_file_multibyte_chars() {
    let root = case_root("check-file-multibyte-chars");
    let path = root.join("AGENTS.md");
    let findings = check_file(&path, &root, 100, 3);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("5 characters"));
}

#[test]
fn check_file_skips_unreadable_file() {
    let root = case_root("check-file-passes-within-limits");
    assert!(check_file(&root.join("missing.md"), &root, 2, 100).is_empty());
}

#[test]
fn advisory_threshold_and_suppression_are_inclusive() {
    let root = case_root("check-file-respects-disable-file-comment");
    let path = root.join("AGENTS.md");
    let content = std::fs::read_to_string(&path).unwrap();
    let chars = content.chars().count();
    let advisory = |max, defer| check_advisory_content(&path, &root, max, 10, &content, defer);
    assert!(advisory(chars, false).is_none());
    assert!(advisory(chars - 1, true).is_none());
    assert!(advisory(chars + 11, true).is_none());
    let finding = advisory(chars + 10, true).unwrap();
    assert!(finding.message.contains("10 remaining"));
}
