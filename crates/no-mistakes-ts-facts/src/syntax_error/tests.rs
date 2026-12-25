use super::{describe, located, split_position, unlocated};
use oxc_diagnostics::{LabeledSpan, OxcDiagnostic};
use oxc_span::Span;

#[test]
fn a_syntax_error_has_a_line_and_a_column_in_characters() {
    let source = "const a = 1;\nconst café = ;\n";
    let offset = source.rfind(';').unwrap() as u32;
    let error = OxcDiagnostic::error("Unexpected token").with_label(Span::new(offset, offset + 1));
    assert_eq!(
        describe(source, &[error]),
        "2:14: syntax error: Unexpected token"
    );
}

#[test]
fn the_other_places_and_the_advice_of_the_parser_are_kept() {
    let source = "const a = {\n  b: 1\n";
    let label = |offset: u32, text: &str| LabeledSpan::at(Span::new(offset, offset), text);
    let error = OxcDiagnostic::error("Expected `}` but found `EOF`")
        .with_labels([label(19, "`}` expected"), label(10, "Opened here")])
        .with_help("Add a `}`");
    assert_eq!(
        describe(source, &[error]),
        "3:1: syntax error: Expected `}` but found `EOF` (Opened here: 1:11; Add a `}`)"
    );
}

#[test]
fn a_position_can_stand_behind_the_path() {
    let error = "/repo/src/bad.ts:1:14: syntax error: Unexpected token";
    let text = "syntax error: Unexpected token";
    assert_eq!(split_position(error), (Some("1:14"), text));
    assert_eq!(split_position(text), (None, text));
    assert_eq!(split_position("no such file"), (None, "no such file"));
}

#[test]
fn an_error_without_a_position_keeps_its_message() {
    let error = OxcDiagnostic::error("File appears to be binary.");
    let text = describe("", &[error]);
    assert_eq!(text, "syntax error: File appears to be binary.");
    assert_eq!(
        located("src/a.ts", &text),
        "src/a.ts: syntax error: File appears to be binary."
    );
    assert_eq!(
        describe("", &[]),
        "syntax error: the parser stopped without a message"
    );
}

#[test]
fn a_quoted_control_character_is_escaped() {
    let error = OxcDiagnostic::error("Invalid Character `\0`").with_label(Span::new(0, 1));
    assert_eq!(
        describe("\0", &[error]),
        r"1:1: syntax error: Invalid Character `\u{0}`"
    );
}

#[test]
fn the_file_is_named_once_however_many_callers_add_it() {
    let once = "src/bad.ts:1:14: syntax error: Unexpected token";
    for error in [
        "1:14: syntax error: Unexpected token",
        "/repo/src/bad.ts:1:14: syntax error: Unexpected token",
        "extracting symbols from /repo/src/bad.ts: /repo/src/bad.ts:1:14: syntax error: Unexpected token",
    ] {
        assert_eq!(located("src/bad.ts", error), once);
    }
    assert_eq!(
        located(
            "src/a.ts",
            "/repo/src/a.ts: syntax error: File appears to be binary."
        ),
        "src/a.ts: syntax error: File appears to be binary."
    );
}

#[test]
fn other_failures_keep_their_text() {
    let error = "unsupported JavaScript/TypeScript file: notes.txt";
    assert_eq!(unlocated(error), None);
    assert_eq!(
        located("notes.txt", error),
        format!("failed to parse notes.txt: {error}")
    );
    assert_eq!(unlocated("a quoted syntax error: in prose"), None);
}
