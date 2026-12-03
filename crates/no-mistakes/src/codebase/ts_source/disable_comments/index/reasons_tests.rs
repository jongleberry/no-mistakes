use super::*;

#[test]
fn directive_reason_extracts_file_inline_next_line_and_rejects_mismatches() {
    let source = concat!(
        "// no-mistakes-disable-file rule-a file reason\n",
        "// no-mistakes-disable-next-line rule-b: next reason\n",
        "const x = 1;\n",
        "const y = 2; // no-mistakes-disable-line rule-c: inline reason\n",
        "const z = 3; // no-mistakes-disable-line rule-d:\n",
    );
    let index = DisableCommentIndex::new(source);
    assert_eq!(
        index
            .directive_reason(
                "rule-a",
                &SuppressionDirective {
                    kind: SuppressionDirectiveKind::File,
                    line: 1,
                },
                true,
            )
            .as_deref(),
        Some("file reason")
    );
    assert_eq!(
        index
            .directive_reason(
                "rule-b",
                &SuppressionDirective {
                    kind: SuppressionDirectiveKind::NextLine,
                    line: 2,
                },
                true,
            )
            .as_deref(),
        Some("next reason")
    );
    assert_eq!(
        index
            .directive_reason(
                "rule-c",
                &SuppressionDirective {
                    kind: SuppressionDirectiveKind::Line,
                    line: 4,
                },
                true,
            )
            .as_deref(),
        Some("inline reason")
    );
    assert_eq!(
        index.directive_reason(
            "rule-d",
            &SuppressionDirective {
                kind: SuppressionDirectiveKind::Line,
                line: 5,
            },
            true,
        ),
        None
    );
    assert_eq!(
        index.directive_reason(
            "rule-a",
            &SuppressionDirective {
                kind: SuppressionDirectiveKind::Line,
                line: 1,
            },
            true,
        ),
        None
    );
    assert_eq!(
        index.line_reason("rule-a", 3, true).map(|(reason, _)| reason).as_deref(),
        Some("file reason")
    );
    assert_eq!(
        index.line_reason("rule-b", 3, true).map(|(reason, _)| reason).as_deref(),
        Some("next reason")
    );
    assert_eq!(
        index.line_reason("rule-c", 4, true).map(|(reason, _)| reason).as_deref(),
        Some("inline reason")
    );
    assert_eq!(index.line_reason("rule-d", 5, true), None);
    assert_eq!(index.line_reason("rule-missing", 3, true), None);
    assert_eq!(
        index.directive_reason(
            "rule-c",
            &SuppressionDirective {
                kind: SuppressionDirectiveKind::Line,
                line: usize::MAX,
            },
            true,
        ),
        None
    );
    assert_eq!(
        index.directive_reason(
            "rule-b",
            &SuppressionDirective {
                kind: SuppressionDirectiveKind::NextLine,
                line: usize::MAX,
            },
            true,
        ),
        None
    );
    assert_eq!(
        index.directive_reason(
            "rule-missing",
            &SuppressionDirective {
                kind: SuppressionDirectiveKind::Line,
                line: 99,
            },
            true,
        ),
        None
    );
    assert_eq!(rule_reason("rule-a", "rule-a"), None);
    assert_eq!(rule_reason("rule-a : why", "rule-a"), Some("why"));
    assert_eq!(rule_reason("rule-a-b explanation", "rule-a"), None);
    assert_eq!(rule_reason("other", "rule-a"), None);
}
