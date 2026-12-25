use super::*;
use std::cell::Cell;
use std::path::PathBuf;

fn fixture(family: &str, path: &str) -> (PathBuf, PathBuf, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(family)
        .join("fixture");
    let path = root.join(path);
    let content = std::fs::read_to_string(&path).unwrap();
    (root, path, content)
}

#[test]
fn line_budget_counts_rust_code_without_parsing() {
    for (file, count) in [
        ("line-counts/empty.rs", 0usize),
        ("line-counts/blank_and_comment.rs", 0),
        ("line-counts/block_comment.rs", 1),
        ("line-counts/char_slash.rs", 1),
        ("line-counts/doc_comment.rs", 1),
        ("line-counts/escaped_char.rs", 1),
        ("line-counts/escaped_quote.rs", 2),
        ("line-counts/inline_block.rs", 1),
        ("line-counts/nested_block.rs", 1),
        ("line-counts/simple.rs", 3),
        ("line-counts/string_block.rs", 2),
        ("line-counts/string_line.rs", 1),
        ("line-counts/lifetime_string.rs", 11),
        ("line-counts/c_raw_string.rs", 9),
        ("line-counts/shebang_and_bom.rs", 2),
        ("unit/physical_vs_code.rs", 3),
        ("unit/raw_string_comment_markers.rs", 2),
        ("unit/byte_raw_string_comment_markers.rs", 2),
        ("unit/multiline_raw_string_comment_markers.rs", 5),
    ] {
        let (root, path, content) = fixture(MAX_LINES_PER_FILE, file);
        let below = count.saturating_sub(1);
        let findings = evaluate(
            &root,
            &path,
            &content,
            RustSourceChecks {
                max_limits: &[below, count],
                inline_tests: false,
                inline_allows: false,
            },
            |_| panic!("line limits must not parse Rust"),
        );
        assert_eq!(findings.len(), usize::from(count > 0), "{file}");
        if count > 0 {
            let (limit, finding) = &findings[0];
            assert_eq!(*limit, Some(below), "{file}");
            assert_eq!(finding.rule, MAX_LINES_PER_FILE, "{file}");
            assert_eq!(finding.line, 1, "{file}");
            assert_eq!(finding.file, file);
        }
    }
}

#[test]
fn each_exceeded_line_limit_reports_its_own_finding() {
    let (root, path, content) = fixture(MAX_LINES_PER_FILE, "line-counts/string_block.rs");
    let findings = evaluate(
        &root,
        &path,
        &content,
        RustSourceChecks {
            max_limits: &[0, 1],
            inline_tests: false,
            inline_allows: false,
        },
        |_| panic!("line limits must not parse Rust"),
    );
    assert_eq!(
        findings
            .iter()
            .map(|(limit, finding)| (*limit, finding.rule.as_str(), finding.line))
            .collect::<Vec<_>>(),
        [
            (Some(0), MAX_LINES_PER_FILE, 1),
            (Some(1), MAX_LINES_PER_FILE, 1)
        ]
    );
}

#[test]
fn rust_attributes_share_a_parse_and_keep_source_lines() {
    for (family, file, parses, expected) in [
        (
            NO_INLINE_TESTS,
            "extra_attrs.rs",
            1,
            &[(NO_INLINE_TESTS, 1), (NO_INLINE_ALLOWS, 2)][..],
        ),
        (NO_INLINE_TESTS, "out_of_line.rs", 1, &[][..]),
        (NO_INLINE_TESTS, "path_cfg.rs", 0, &[][..]),
        (NO_INLINE_TESTS, "cfg_fn.rs", 1, &[(NO_INLINE_TESTS, 1)][..]),
        (
            NO_INLINE_TESTS,
            "cfg_use.rs",
            1,
            &[(NO_INLINE_TESTS, 1)][..],
        ),
        (
            NO_INLINE_TESTS,
            "whitespace_cfg.rs",
            1,
            &[(NO_INLINE_TESTS, 1)][..],
        ),
        (NO_INLINE_ALLOWS, "expect.rs", 1, &[][..]),
        (
            NO_INLINE_ALLOWS,
            "path_allow.rs",
            1,
            &[(NO_INLINE_ALLOWS, 1)][..],
        ),
        (
            NO_INLINE_ALLOWS,
            "namespaced_allow.rs",
            1,
            &[(NO_INLINE_ALLOWS, 1)][..],
        ),
    ] {
        let (root, path, content) = fixture(family, &format!("unit/{file}"));
        let calls = Cell::new(0);
        let findings = evaluate(
            &root,
            &path,
            &content,
            RustSourceChecks {
                max_limits: &[],
                inline_tests: true,
                inline_allows: true,
            },
            |source| {
                calls.set(calls.get() + 1);
                syn::parse_file(source)
            },
        );
        assert_eq!(calls.get(), parses, "{file}");
        assert_eq!(
            findings
                .iter()
                .map(|(_, f)| (f.rule.as_str(), f.line))
                .collect::<Vec<_>>(),
            expected,
            "{file}",
        );
    }
}

#[test]
fn malformed_rust_reports_only_requested_checks_with_markers() {
    for (file, requested, expected) in [
        (
            "both-markers.rs",
            true,
            &[NO_INLINE_TESTS, NO_INLINE_ALLOWS][..],
        ),
        ("both-markers.rs", false, &[NO_INLINE_ALLOWS][..]),
        ("negative-marker.rs", true, &[][..]),
    ] {
        let (root, path, content) = fixture("file-input-analysis", &format!("rust-allows/{file}"));
        let calls = Cell::new(0);
        let findings = evaluate(
            &root,
            &path,
            &content,
            RustSourceChecks {
                max_limits: &[],
                inline_tests: requested,
                inline_allows: true,
            },
            |source| {
                calls.set(calls.get() + 1);
                syn::parse_file(source)
            },
        );
        assert_eq!(calls.get(), usize::from(!expected.is_empty()), "{file}");
        assert_eq!(
            findings
                .iter()
                .map(|(_, f)| (f.rule.as_str(), f.target.as_deref()))
                .collect::<Vec<_>>(),
            expected
                .iter()
                .map(|rule| (*rule, Some("unanalyzable")))
                .collect::<Vec<_>>(),
            "{file}",
        );
    }
}
