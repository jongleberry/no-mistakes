use super::super::parse_unified_diff_checked;
use std::path::PathBuf;

const SAMPLE_DIFF: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/fixture/sample.diff"
);
const TRUNCATED_HUNK_MULTI: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/truncated-first-hunk-multi-file.diff"
);
const TRUNCATED_HEADER_MULTI: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/truncated-first-header-multi-file.diff"
);
const TRUNCATED_MODE_MULTI: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/truncated-first-mode-multi-file.diff"
);
const FORMAT_PATCH_QUOTED: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/format-patch-quoted-headers.patch"
);
const FORMAT_PATCH_NO_SEP: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/format-patch-quoted-headers-no-sep.patch"
);
const FORMAT_PATCH_TRUNCATED_AFTER_SEP: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/format-patch-truncated-after-sep.patch"
);

#[test]
fn rejects_orphan_sections_before_first_git_block_across_saved_fixtures() {
    for diff in [
        TRUNCATED_HUNK_MULTI,
        TRUNCATED_HEADER_MULTI,
        TRUNCATED_MODE_MULTI,
        FORMAT_PATCH_TRUNCATED_AFTER_SEP,
    ] {
        let err = parse_unified_diff_checked(diff).unwrap_err();
        assert!(
            err.to_string().contains("expected a `diff --git` header"),
            "unexpected error for {diff}: {err:#}"
        );
    }
}

#[test]
fn accepts_format_patch_and_commit_message_preambles_from_saved_fixtures() {
    for diff in [FORMAT_PATCH_QUOTED, FORMAT_PATCH_NO_SEP] {
        let files = parse_unified_diff_checked(diff).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, PathBuf::from("b.mts"));
    }
}

#[test]
fn handles_empty_and_whitespace_only_diffs() {
    assert!(parse_unified_diff_checked("").unwrap().is_empty());
    assert!(parse_unified_diff_checked("   \n\t\n").unwrap().is_empty());
}

#[test]
fn accepts_mail_headers_without_separator_and_indented_git_show_examples() {
    let mail_without_sep = format!(
        "From: Test Author <test@example.com>\nSubject: [PATCH] docs\n\nExample:\n--- a/x.ts\n+++ b/x.ts\n\n{SAMPLE_DIFF}"
    );
    let git_show_indented = format!(
        "commit 0123456789abcdef\nAuthor: Test <test@example.com>\n\n    From note\n    index notes\n    --- a/x.ts\n    +++ b/x.ts\n    @@ -1 +1 @@\n\n{SAMPLE_DIFF}"
    );
    let prose_prefixes = format!("From not-hex line\nindex not-a-range\n\n{SAMPLE_DIFF}");
    for diff in [mail_without_sep, git_show_indented, prose_prefixes] {
        let files = parse_unified_diff_checked(&diff).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, PathBuf::from("b.mts"));
    }
    assert!(super::validate_preamble(&["", "   "]).is_ok());
    assert!(!super::is_format_patch_header_block(&["   "]));
}

#[test]
fn rejects_orphan_top_headers_metadata_and_malformed_git_paths() {
    let top_pair = format!("--- a/b.mts\n+++ b/b.mts\n{SAMPLE_DIFF}");
    let new_mode = format!("new file mode 100644\n{SAMPLE_DIFF}");
    let mode_change = format!("old mode 100644\nnew mode 100755\n{SAMPLE_DIFF}");
    let rename = format!("rename from a.mts\n{SAMPLE_DIFF}");
    let copy = format!("copy from a.mts\n{SAMPLE_DIFF}");
    let binary_patch = format!("GIT binary patch\n{SAMPLE_DIFF}");
    let binary_files = format!("Binary files a/x.png and b/x.png differ\n{SAMPLE_DIFF}");
    let non_diff = "just plain text\nwithout headers\n";
    for diff in [
        top_pair.as_str(),
        new_mode.as_str(),
        mode_change.as_str(),
        rename.as_str(),
        copy.as_str(),
        binary_patch.as_str(),
        binary_files.as_str(),
        non_diff,
    ] {
        let err = parse_unified_diff_checked(diff).unwrap_err();
        assert!(
            err.to_string().contains("expected a `diff --git` header"),
            "unexpected error for {diff}: {err:#}"
        );
    }

    let malformed_path = "diff --git \"a/unterminated b/ok.ts\n";
    let err = parse_unified_diff_checked(malformed_path).unwrap_err();
    assert!(
        err.to_string().contains("malformed path"),
        "unexpected error: {err:#}"
    );
}
