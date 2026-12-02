use super::{collect_uses_from_root, ActionUse};
use crate::codebase::yaml_document::Document;

fn collect_uses<'doc>(
    doc: &'doc Document,
    source_lines: &[&str],
) -> (Vec<ActionUse<'doc>>, Vec<usize>) {
    collect_uses_from_root(doc, 0, source_lines)
}

fn parse_valid(source: &str) -> Document {
    let (doc, incomplete_line) = Document::parse_with_comments(source);
    assert_eq!(incomplete_line, None);
    doc
}

fn lines_for(source: &str) -> Vec<usize> {
    let doc = parse_valid(source);
    let source_lines: Vec<&str> = source.lines().collect();
    let (uses, incomplete) = collect_uses(&doc, &source_lines);
    assert!(incomplete.is_empty());
    uses.into_iter().map(|item| item.line).collect()
}

#[test]
fn flow_block_and_comment_shapes_resolve_to_exact_lines() {
    assert_eq!(
        lines_for("- uses: actions/checkout@de0fac2e4500dabe0009e67214ff5f5447ce83dd # v6.0.2"),
        vec![1]
    );
    assert_eq!(
        lines_for("steps: [{ uses: actions/checkout@v4 }, { uses: actions/setup-node@v4 }]"),
        vec![1, 1]
    );
    assert_eq!(
        lines_for("- run: |\n    echo { uses: actions/checkout@v4 }\n- uses: actions/checkout@v4"),
        vec![3]
    );
    assert_eq!(
        lines_for("- uses: | # v6.0.2\n    # still the block\n    actions/checkout@sha"),
        vec![3]
    );
}

#[test]
fn block_header_and_folded_quote_preserve_version_comment_lines() {
    let block = "- uses: >- # v6.0.2\n    actions/checkout@sha\n";
    let doc = parse_valid(block);
    let (uses, incomplete) = collect_uses(&doc, &block.lines().collect::<Vec<_>>());
    assert!(incomplete.is_empty());
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].line, 2);
    assert_eq!(doc.comment(uses[0].comment_line), Some("# v6.0.2"));

    let folded =
        "- { uses: \"actions/checkout@\\\nde0fac2e4500dabe0009e67214ff5f5447ce83dd\" } # v6.0.2\n";
    let doc = parse_valid(folded);
    let (uses, incomplete) = collect_uses(&doc, &folded.lines().collect::<Vec<_>>());
    assert!(incomplete.is_empty());
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].line, 1);
    assert_eq!(doc.comment(uses[0].comment_line), Some("# v6.0.2"));
}

#[test]
fn matrix_and_input_uses_are_skipped_while_aliases_and_env_jobs_keep_lines() {
    let source = "\
jobs:
  env:
    uses: owner/repo/.github/workflows/reuse.yml@v4
  steps:
    uses: owner/repo/.github/workflows/other.yml@v4
  build:
    strategy:
      matrix:
        include:
          - &shared { uses: actions/checkout@v4 }
          - steps: [{ uses: metadata }]
    steps:
      - *shared
      - uses: actions/setup-node@v4
        with:
          uses: ignored
";
    assert_eq!(lines_for(source), vec![3, 5, 13, 14]);
}

#[test]
fn aliased_steps_and_jobs_use_the_defining_comment_line() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/pass/.github/workflows/aliased-container.yml"
    ));
    let doc = parse_valid(source);
    let (uses, incomplete) = collect_uses(&doc, &source.lines().collect::<Vec<_>>());
    assert!(incomplete.is_empty());
    assert_eq!(
        uses.iter()
            .map(|item| (item.line, item.comment_line))
            .collect::<Vec<_>>(),
        [(8, 8), (9, 8), (10, 8), (10, 8)]
    );
    assert!(uses
        .iter()
        .all(|item| doc.comment(item.comment_line) == Some("# v6.0.2")));
}

#[test]
fn cyclic_steps_stop_at_the_active_node_and_keep_alias_occurrences() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/cases/alias-paths.yml"
    ));
    let doc = parse_valid(source);
    let source_lines: Vec<_> = source.lines().collect();
    let (uses, incomplete) = collect_uses(&doc, &source_lines);
    assert!(incomplete.is_empty());
    assert_eq!(
        uses.iter().map(|usage| usage.line).collect::<Vec<_>>(),
        [8, 9, 10]
    );
    assert_eq!(uses[0].value, "actions/checkout@v4");
    assert!(std::ptr::eq(uses[0].value, uses[1].value));
    assert!(std::ptr::eq(uses[0].value, uses[2].value));
}

#[test]
fn shared_steps_keep_each_jobs_action_occurrence_within_the_budget() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/cases/shared-steps/.github/workflows/ci.yml"
    ));
    assert_eq!(lines_for(source), [7, 17, 18, 19, 20, 21]);
}

#[test]
fn alias_budget_reports_one_document_and_keeps_later_actions() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-pinned-hash/fixture/cases/alias-budget/.github/workflows/ci.yml"
    ));
    let doc = parse_valid(source);
    let source_lines: Vec<_> = source.lines().collect();
    let (uses, incomplete) = collect_uses(&doc, &source_lines);
    assert_eq!(incomplete, vec![1]);
    assert!(uses.len() < 3_usize.pow(7));
    assert_eq!(uses.last().map(|usage| usage.line), Some(33));
}
