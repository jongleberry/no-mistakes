use pulldown_cmark::{CodeBlockKind, Event, Options as MarkdownOptions, Parser, Tag};
use std::path::PathBuf;

// Output cases moved to cli_mrf_snapshot_markdown_structure_budget. Keep parser
// counts, line-ending fixture bytes, and errors that abort before check JSON.

fn line_count(content: &str) -> usize {
    super::markdown_line_count(content)
}

fn counts(content: &str) -> (usize, usize) {
    let mut tables = 0;
    let mut mermaid = 0;
    for event in Parser::new_ext(content, MarkdownOptions::all()) {
        match event {
            Event::Start(Tag::Table(_)) => tables += 1,
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info
                    .split_whitespace()
                    .next()
                    .is_some_and(|token| token.eq_ignore_ascii_case("mermaid")) =>
            {
                mermaid += 1;
            }
            _ => {}
        }
    }
    (tables, mermaid)
}

#[test]
fn counts_gfm_tables_and_mermaid_fences() {
    assert_eq!(
        counts("| a |\n| --- |\n| b |\n```mermaid\ngraph TD\n```"),
        (1, 1)
    );
    assert_eq!(counts("    ```mermaid\n"), (0, 0));
}

#[test]
fn line_count_treats_empty_markdown_as_zero_lines() {
    assert_eq!(line_count(""), 0);
}

#[test]
fn saved_line_ending_fixtures_keep_cr_and_crlf() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/rules/markdown-structure-budget");
    let crlf = std::fs::read(root.join("exact-crlf.md")).unwrap();
    assert!(crlf.windows(2).any(|pair| pair == b"\r\n"));
    let cr = std::fs::read(root.join("exact-cr.md")).unwrap();
    assert!(cr.contains(&b'\r'));
    assert!(!cr.windows(2).any(|pair| pair == b"\r\n"));
}
