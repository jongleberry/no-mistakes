use no_mistakes_metrics::duplication::{
    collect_rust_tokens, collect_tokens, detect, detect_selected, DuplicationSource, SourceToken,
};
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
    let parsed = Parser::new(
        &allocator,
        &source,
        SourceType::from_path(filename).unwrap(),
    )
    .with_config(TokensParserConfig)
    .parse();
    assert!(parsed.diagnostics.is_empty());
    collect_tokens(&parsed.program, &source, &parsed.tokens)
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
    let selected = detect_selected(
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
        None,
        |mut candidates| {
            assert!(candidates.iter().all(|matched| {
                matched.first.fingerprint.is_empty() && matched.second.fingerprint.is_empty()
            }));
            candidates.truncate(1);
            candidates
        },
    );
    assert!(!result.is_empty());
    assert_eq!(selected, result[..1]);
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
    assert!(!split.is_empty());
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
            && clone.first.end_line == 8
            && clone.second.start_line == 10
            && clone.second.end_line == 17));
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

fn compare(
    first: &str,
    second: &str,
    suppressed: &[(u32, u32)],
    min_tokens: usize,
) -> Vec<no_mistakes_metrics::duplication::CloneMatch> {
    detect(
        &[
            DuplicationSource {
                file: first,
                tokens: &tokens(first),
                suppressed,
            },
            DuplicationSource {
                file: second,
                tokens: &tokens(second),
                suppressed: &[],
            },
        ],
        min_tokens,
        2,
    )
}

#[test]
fn suppressed_blank_line_splits_token_stream() {
    let (first, second) = ("blank-send.ts", "send.ts");
    assert!(compare(first, second, &[], 20).iter().any(|matched| {
        matched.first.file == first && matched.first.start_line < 4 && matched.first.end_line > 4
    }));
    let split = compare(first, second, &[(4, 4)], 20);
    assert!(!split.is_empty());
    assert!(split.iter().all(|matched| {
        matched.first.file != first || matched.first.start_line > 4 || matched.first.end_line < 4
    }));
}

#[test]
fn one_line_clones_preserve_explicit_property_keys() {
    let first = "one-line.ts";
    let same = compare(first, "one-line-renamed.ts", &[], 9);
    assert!(same
        .iter()
        .any(|matched| matched.first.matched_lines == 1 && matched.second.matched_lines == 1));
    assert!(compare(first, "one-line-different-key.ts", &[], 9).is_empty());
}

#[test]
fn retains_qualifying_intermediate_gap_joins() {
    let matches = compare("chain-send.ts", "chain-refund.ts", &[], 16);
    assert!(matches.iter().any(|matched| {
        matched.first.start_line == 1
            && (8..=10).contains(&matched.first.end_line)
            && (0.95..1.0).contains(&matched.similarity)
    }));
    assert!(matches.iter().any(|matched| {
        matched.first.start_line == 1
            && matched.first.end_line > 10
            && (0.5..0.95).contains(&matched.similarity)
    }));
    let filtered = detect_selected(
        &[
            DuplicationSource {
                file: "chain-send.ts",
                tokens: &tokens("chain-send.ts"),
                suppressed: &[],
            },
            DuplicationSource {
                file: "chain-refund.ts",
                tokens: &tokens("chain-refund.ts"),
                suppressed: &[],
            },
        ],
        16,
        2,
        Some(&|matched| matched.similarity >= 0.95),
        |matches| matches,
    );
    assert_eq!(
        filtered
            .iter()
            .filter(|matched| { matched.first.start_line == 1 && matched.similarity < 1.0 })
            .count(),
        1
    );
    assert!(filtered.iter().any(|matched| {
        matched.first.start_line == 1
            && (8..=10).contains(&matched.first.end_line)
            && (0.95..1.0).contains(&matched.similarity)
    }));
}

#[test]
fn gap_joins_can_start_at_a_later_segment() {
    let matches = compare("suffix-send.ts", "suffix-refund.ts", &[], 16);
    let qualifies = |matched: &&no_mistakes_metrics::duplication::CloneMatch| {
        matched.first.matched_lines >= 8
            && matched.second.matched_lines >= 8
            && matched.similarity >= 0.95
    };
    let eligible = matches.iter().filter(qualifies).collect::<Vec<_>>();
    assert!(!eligible.is_empty(), "{matches:#?}");
    assert!(eligible.iter().all(|matched| matched.first.start_line > 1));
}

#[test]
fn jsx_prop_names_are_not_renamed() {
    let left = tokens("jsx-pending.tsx");
    let right = tokens("jsx-queued.tsx");
    let detect_pair = |right| {
        detect(
            &[
                DuplicationSource {
                    file: "left.tsx",
                    tokens: &left,
                    suppressed: &[],
                },
                DuplicationSource {
                    file: "right.tsx",
                    tokens: right,
                    suppressed: &[],
                },
            ],
            left.len() - 1,
            0,
        )
    };
    assert!(!detect_pair(&left).is_empty());
    assert!(detect_pair(&right).is_empty());
}

#[test]
fn intrinsic_jsx_tags_are_fixed_and_component_references_can_rename() {
    assert!(compare("jsx-div.tsx", "jsx-div.tsx", &[], 14).is_empty());
    assert!(!compare("jsx-div.tsx", "jsx-div-renamed.tsx", &[], 14).is_empty());
    assert!(compare("jsx-div.tsx", "jsx-span.tsx", &[], 14).is_empty());
    assert!(!compare("jsx-component-a.tsx", "jsx-component-b.tsx", &[], 14).is_empty());
    assert!(compare(
        "jsx-namespaced-rect.tsx",
        "jsx-namespaced-path.tsx",
        &[],
        18
    )
    .is_empty());
}

#[test]
fn actual_gap_matches_require_a_consistent_identifier_mapping() {
    let left = "rename-gap-left.ts";
    for (right, should_join) in [
        ("rename-gap-consistent.ts", true),
        ("rename-gap-conflict.ts", false),
    ] {
        let matches = compare(left, right, &[], 18);
        assert!(matches
            .iter()
            .any(|matched| matched.first.file != matched.second.file));
        let joined = matches.iter().any(|matched| {
            matched.first.file != matched.second.file
                && matched.first.start_line < 5
                && matched.first.end_line > 5
                && matched.second.start_line < 5
                && matched.second.end_line > 5
        });
        assert_eq!(joined, should_join, "{matches:#?}");
    }
}

fn rust_tokens(filename: &str) -> Vec<SourceToken> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/metrics/duplication")
        .join(filename);
    let source = std::fs::read_to_string(path).unwrap();
    collect_rust_tokens(&source).unwrap()
}

#[test]
fn rust_tokens_ignore_doc_comments_and_keep_path_segments_fixed() {
    let left = rust_tokens("rust-path-a.rs");
    let right = rust_tokens("rust-path-b.rs");
    let diff = rust_tokens("rust-path-different.rs");
    let same = detect(
        &[
            DuplicationSource {
                file: "rust-path-a.rs",
                tokens: &left,
                suppressed: &[],
            },
            DuplicationSource {
                file: "rust-path-b.rs",
                tokens: &right,
                suppressed: &[],
            },
        ],
        35,
        0,
    );
    assert!(
        !same.is_empty(),
        "renamed Rust clone with different doc comments should match"
    );
    let different = detect(
        &[
            DuplicationSource {
                file: "rust-path-a.rs",
                tokens: &left,
                suppressed: &[],
            },
            DuplicationSource {
                file: "rust-path-different.rs",
                tokens: &diff,
                suppressed: &[],
            },
        ],
        35,
        0,
    );
    assert!(
        different.is_empty(),
        "differing :: path segment (io vs fmt) should break full clone: {different:#?}"
    );
    let invalid = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/languages/rust/broken/invalid.rs");
    let invalid_source = std::fs::read_to_string(invalid).unwrap();
    assert!(collect_rust_tokens(&invalid_source).is_err());
    assert!(!rust_tokens("rust-struct.rs").is_empty());

    let spaced = collect_rust_tokens("fn a(x: &u32) -> &u32 { let v = &x; v }").unwrap();
    let compact = collect_rust_tokens("fn a(x: &u32) -> &u32 { let v=&x; v }").unwrap();
    assert_eq!(spaced.len(), compact.len());
}
