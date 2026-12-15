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
const FORMAT_PATCH_TRUNCATED_DELETES_DASHES: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/format-patch-truncated-deletes-dashes.patch"
);
const COMBINED_MERGE_BEFORE_GIT: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/combined-merge-before-git.diff"
);
const FORMAT_PATCH_NO_STAT_QUOTED_HUNK: &str = include_str!(
    "../../../../../../test-cases/codebase-analysis/tests-impact-diff/patches/format-patch-no-stat-quoted-hunk.patch"
);

#[test]
fn rejects_orphan_sections_before_first_git_block_across_saved_fixtures() {
    for diff in [
        TRUNCATED_HUNK_MULTI,
        TRUNCATED_HEADER_MULTI,
        TRUNCATED_MODE_MULTI,
        FORMAT_PATCH_TRUNCATED_AFTER_SEP,
        FORMAT_PATCH_TRUNCATED_DELETES_DASHES,
        COMBINED_MERGE_BEFORE_GIT,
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
    for diff in [
        FORMAT_PATCH_QUOTED,
        FORMAT_PATCH_NO_SEP,
        FORMAT_PATCH_NO_STAT_QUOTED_HUNK,
    ] {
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
    let prose_combined_fence = format!("Notes:\n@@@ not a hunk\n   @@@ -1 +1 @@@\n\n{SAMPLE_DIFF}");
    for diff in [
        mail_without_sep,
        git_show_indented,
        prose_prefixes,
        prose_combined_fence,
    ] {
        let files = parse_unified_diff_checked(&diff).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, PathBuf::from("b.mts"));
    }
    assert!(super::validate_preamble(&["", "   "]).is_ok());
    assert!(super::format_patch_body_start(&["   "]).is_none());
    assert!(super::format_patch_body_start(&["From: a@b.c"]).is_none());
}

#[test]
fn accepts_diffstat_summary_and_binary_variants() {
    let bin_stat = format!(
        "From 0123456789abcdef Mon Sep 17 00:00:00 2001\nSubject: [PATCH] bin\n---\n img.png | Bin 0 -> 42 bytes\n create mode 100644 img.png\n\n{SAMPLE_DIFF}"
    );
    let single_file_stat = format!(
        "Date: Mon, 14 Dec 2026 00:00:00 +0000\nSubject: [PATCH] one\n---\n 1 file changed, 1 insertion(+)\n\n{SAMPLE_DIFF}"
    );
    for diff in [bin_stat, single_file_stat] {
        let files = parse_unified_diff_checked(&diff).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, PathBuf::from("b.mts"));
    }
}

#[test]
fn rejects_orphan_top_headers_metadata_combined_and_trailing_dash_deletions() {
    let top_pair = format!("--- a/b.mts\n+++ b/b.mts\n{SAMPLE_DIFF}");
    let new_mode = format!("new file mode 100644\n{SAMPLE_DIFF}");
    let mode_change = format!("old mode 100644\nnew mode 100755\n{SAMPLE_DIFF}");
    let rename = format!("rename from a.mts\n{SAMPLE_DIFF}");
    let copy = format!("copy from a.mts\n{SAMPLE_DIFF}");
    let binary_patch = format!("GIT binary patch\n{SAMPLE_DIFF}");
    let binary_files = format!("Binary files a/x.png and b/x.png differ\n{SAMPLE_DIFF}");
    let trailing_dashes = format!(
        "From 0123456789abcdef Mon Sep 17 00:00:00 2001\nSubject: [PATCH] x\n---\n b.mts | 1 -\n\n@@ -1 +0,0 @@\n---\n\n{SAMPLE_DIFF}"
    );
    let combined_after_git =
        format!("{SAMPLE_DIFF}\ndiff --combined deleted-route.mts\nindex 111,222..333\n");
    let combined_hunk_before_git =
        format!("commit 1234\n\n@@@ -1,2 -1,2 +1,3 @@@\n  ctx\n++add\n{SAMPLE_DIFF}");
    let no_stat_real_hunk = format!(
        "From 0123456789abcdef Mon Sep 17 00:00:00 2001\nSubject: [PATCH] x\n\n@@ -1,2 +1,3 @@\n ctx\n-old\n+new\n{SAMPLE_DIFF}"
    );
    let non_diff = "just plain text\nwithout headers\n";
    for diff in [
        top_pair.as_str(),
        new_mode.as_str(),
        mode_change.as_str(),
        rename.as_str(),
        copy.as_str(),
        binary_patch.as_str(),
        binary_files.as_str(),
        trailing_dashes.as_str(),
        combined_after_git.as_str(),
        combined_hunk_before_git.as_str(),
        no_stat_real_hunk.as_str(),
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
