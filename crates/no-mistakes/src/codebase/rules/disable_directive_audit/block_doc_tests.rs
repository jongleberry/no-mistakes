use super::tests::{audit_directives_for_path, root};
use super::*;
use crate::codebase::ts_source::{project_directive as project, DisableDirective};

#[test]
fn rust_block_docs_share_fence_groups_and_preserve_physical_locations() {
    let source =
        include_str!("../../../../../../fixtures/rules/disable-directive-audit/rust-block-docs.rs");
    let directives = audit_directives_for_path(source, Path::new("example.rs"));
    let docs: Vec<_> = directives
        .iter()
        .filter(|(_, doc)| *doc)
        .map(|(item, _)| (item.rule.as_str(), project(item.directive)))
        .collect();
    assert_eq!(
        docs.iter().map(|(rule, _)| *rule).collect::<Vec<_>>(),
        vec![
            "rust-max-lines-per-file",
            "outer-single",
            "outer-decorated",
            "inner-multiline",
            "after-backtick",
            "after-tilde",
            "after-cross-block",
            "after-code-boundary",
            "inner-kind-boundary",
            "after-lifetime",
        ]
    );
    let lines: Vec<_> = directives
        .iter()
        .filter(|(_, doc)| *doc)
        .map(|(item, _)| match item.directive {
            DisableDirective::File { line }
            | DisableDirective::Line { line }
            | DisableDirective::NextLine { line } => line,
        })
        .collect();
    assert_eq!(lines, vec![1, 2, 4, 8, 15, 24, 32, 37, 39, 49]);
    // These audit records must never become effective suppressions.
    let ordinary: Vec<_> = audit_directives_for_path(source, Path::new("example.rs"))
        .into_iter()
        .filter_map(|(item, ineffective)| (!ineffective).then_some(item))
        .collect();
    assert_eq!(ordinary.len(), 1);
    assert_eq!(
        ordinary[0].directive,
        DisableDirective::NextLine { line: 50 }
    );
}

#[test]
fn rust_block_doc_audit_reuses_sources_and_explains_plain_comment_fix() {
    let root = root();
    let file = root.join("rust-block-docs.rs");
    let mut config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../../../fixtures/rules/disable-directive-audit/disabled.yml"
    ))
    .unwrap();
    config.rules[0].rule = "rust-max-lines-per-file".into();
    config.rules[0].include = vec!["rust-block-docs.rs".into()];
    let sources = super::super::source_store_for_files(std::slice::from_ref(&file));
    let prepared = PreparedDisableDirectives::prepare(&root, &config, &[file], &sources).unwrap();
    let findings = prepared.findings(&[]);
    assert!(findings.iter().any(|item| item.line == 1
        && item.rule == "invalid-disable-directive"
        && item.message.contains("rust-max-lines-per-file")
        && item.message.contains("plain `//`")));
    assert_eq!(sources.physical_read_count(), 1);
}

#[test]
fn rust_block_docs_preserve_bom_and_crlf_line_numbers() {
    let source = include_str!(
        "../../../../../../fixtures/rules/disable-directive-audit/rust-block-docs-crlf.rs"
    );
    let docs = audit_directives_for_path(source, Path::new("example.rs"));
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0].0.directive, DisableDirective::File { line: 1 });
    assert_eq!(docs[1].0.directive, DisableDirective::NextLine { line: 3 });
    assert!(docs.iter().all(|(_, ineffective)| *ineffective));
}

#[test]
fn rust_block_doc_fences_span_ordinary_multiline_comment_gaps() {
    let source = include_str!(
        "../../../../../../fixtures/rules/disable-directive-audit/rust-block-doc-comment-gap.rs"
    );
    let docs = audit_directives_for_path(source, Path::new("example.rs"));
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].0.rule, "after-ordinary-block-fence");
    assert_eq!(docs[0].0.directive, DisableDirective::Line { line: 8 });
    assert!(docs[0].1);
}

#[test]
fn rust_ordinary_comments_preserve_adjacent_directives_and_code_boundaries() {
    let source = include_str!(
        "../../../../../../fixtures/rules/disable-directive-audit/comment-boundaries.rs"
    );
    let items = audit_directives_for_path(source, Path::new("example.rs"));
    let records: Vec<_> = items
        .iter()
        .map(|(item, doc)| (item.rule.as_str(), item.directive, *doc))
        .collect();
    assert_eq!(
        records,
        [
            ("duplication", DisableDirective::File { line: 4 }, false),
            ("duplication", DisableDirective::Line { line: 7 }, false),
            ("duplication", DisableDirective::Line { line: 10 }, false),
            ("another", DisableDirective::Line { line: 10 }, false),
            ("duplication", DisableDirective::File { line: 15 }, true),
            ("duplication", DisableDirective::Line { line: 5 }, true),
        ]
    );
}

#[test]
fn ruby_adjacent_hash_keeps_leading_only_directives_out_of_code() {
    let source = include_str!("../../../../../../fixtures/rules/disable-directive-audit/inline.rb");
    let items = audit_directives_for_path(source, Path::new("example.rb"));
    assert_eq!(
        items
            .into_iter()
            .map(|(item, misplaced)| (item.directive, misplaced))
            .collect::<Vec<_>>(),
        [
            (DisableDirective::File { line: 1 }, true),
            (DisableDirective::NextLine { line: 2 }, true),
            (DisableDirective::Line { line: 3 }, false),
            (DisableDirective::NextLine { line: 4 }, false),
        ]
    );
}

#[test]
fn rust_block_placement_distinguishes_leading_comments_and_retains_unknown_rules() {
    let source =
        include_str!("../../../../../../fixtures/rules/disable-directive-audit/placement.rs");
    let items = audit_directives_for_path(source, Path::new("example.rs"));
    let records: Vec<_> = items
        .iter()
        .map(|(item, misplaced)| (item.rule.as_str(), item.directive, *misplaced))
        .collect();
    assert_eq!(
        records,
        [
            ("duplication", DisableDirective::NextLine { line: 3 }, true),
            ("duplication", DisableDirective::NextLine { line: 4 }, true),
            ("duplication", DisableDirective::File { line: 6 }, false),
            ("duplicaton", DisableDirective::File { line: 8 }, false),
            (
                "rust-no-inline-tests",
                DisableDirective::File { line: 9 },
                true
            ),
            (
                "duplication",
                DisableDirective::NextLine { line: 10 },
                false
            ),
        ]
    );
}
