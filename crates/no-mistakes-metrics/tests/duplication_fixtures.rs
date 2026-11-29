use no_mistakes_metrics::duplication::{collect_tokens, detect, DuplicationSource, SourceToken};
use oxc_allocator::Allocator;
use oxc_parser::{config::TokensParserConfig, Parser};
use oxc_span::SourceType;
use std::path::Path;

fn tokens(filename: &str) -> Vec<SourceToken> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/metrics/duplication")
        .join(filename);
    let source = std::fs::read_to_string(path).unwrap();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts())
        .with_config(TokensParserConfig)
        .parse();
    assert!(parsed.diagnostics.is_empty());
    collect_tokens(&source, &parsed.tokens)
}

#[test]
fn detects_consistent_renames_and_honors_suppression_boundaries() {
    let send = tokens("send.ts");
    let refund = tokens("refund.ts");
    let result = detect(
        &[
            DuplicationSource {
                file: "send.ts",
                tokens: &send,
                suppressed: &[],
            },
            DuplicationSource {
                file: "refund.ts",
                tokens: &refund,
                suppressed: &[],
            },
        ],
        20,
        0,
    );
    assert!(!result.is_empty());
    insta::assert_snapshot!(
        "renamed_clone",
        serde_json::to_string_pretty(&result).unwrap()
    );

    let split = detect(
        &[
            DuplicationSource {
                file: "send.ts",
                tokens: &send,
                suppressed: &[(4, 4)],
            },
            DuplicationSource {
                file: "refund.ts",
                tokens: &refund,
                suppressed: &[],
            },
        ],
        20,
        2,
    );
    assert!(split.iter().all(|clone| [&clone.first, &clone.second]
        .iter()
        .all(|span| span.file != "send.ts" || span.start_line > 4 || span.end_line < 4)));
}

#[test]
fn reports_distinct_clones_in_one_file() {
    let source = tokens("repeated.ts");
    let result = detect(
        &[DuplicationSource {
            file: "repeated.ts",
            tokens: &source,
            suppressed: &[],
        }],
        25,
        0,
    );
    assert!(result
        .iter()
        .any(|clone| clone.first.file == clone.second.file
            && clone.first.end_line < clone.second.start_line));
}

#[test]
fn reports_partial_similarity_when_joining_across_a_gap() {
    let send = tokens("gaps-send.ts");
    let refund = tokens("gaps-refund.ts");
    let result = detect(
        &[
            DuplicationSource {
                file: "send.ts",
                tokens: &send,
                suppressed: &[],
            },
            DuplicationSource {
                file: "refund.ts",
                tokens: &refund,
                suppressed: &[],
            },
        ],
        16,
        1,
    );
    assert!(result.iter().any(|matched| matched.similarity == 1.0));
    assert!(result
        .iter()
        .any(|matched| matched.similarity < 1.0 && matched.similarity > 0.8));
}
