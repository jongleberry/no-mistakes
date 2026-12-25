use super::written_disable_directive;
use crate::disable_comments::{listed_rules, DisableDirective};

const QUOTE: &str = "const Note = () => <p>Don't</p>;\n";

fn written(line: &str) -> Option<DisableDirective> {
    written_disable_directive(&format!("{QUOTE}{line}\n"), Some(2), "example")
}

#[test]
fn an_earlier_apostrophe_does_not_hide_the_directive() {
    for line in [
        "query( // no-mistakes-disable-line example: reviewed",
        "query(  # no-mistakes-disable-line example",
        "query( /* no-mistakes-disable-line example: reviewed */",
    ] {
        assert_eq!(
            written(line),
            Some(DisableDirective::Line { line: 2 }),
            "{line}"
        );
    }
}

#[test]
fn another_rule_or_plain_text_is_not_a_directive() {
    for line in [
        "query( // no-mistakes-disable-line example-two: reviewed",
        "query( // no-mistakes-disable-lines example",
        "query( no-mistakes-disable-line example",
        "query(",
    ] {
        assert_eq!(written(line), None, "{line}");
    }
    assert_eq!(written_disable_directive(QUOTE, Some(9), "example"), None);
    assert_eq!(written_disable_directive(QUOTE, None, "example"), None);
}

#[test]
fn a_one_line_block_comment_covers_the_statement_below() {
    for above in [
        "/* no-mistakes-disable-next-line example: reviewed */",
        "  {/* no-mistakes-disable-next-line example */}",
        "\u{FEFF}/*no-mistakes-disable-next-line example*/",
    ] {
        let source = format!("{above}\nquery(\n");
        assert_eq!(
            written_disable_directive(&source, Some(2), "example"),
            Some(DisableDirective::NextLine { line: 1 }),
            "{above}"
        );
        assert_eq!(written_disable_directive(&source, Some(3), "example"), None);
    }
}

#[test]
fn a_block_comment_that_cannot_cover_the_next_line_is_not_a_directive() {
    for above in [
        "/* no-mistakes-disable-next-line example-two: reviewed */",
        "/* no-mistakes-disable-line example: reviewed */",
        "/* no-mistakes-disable-next-line example: left open",
        "/* see no-mistakes-disable-next-line example */",
        "run(); /* no-mistakes-disable-next-line example */",
        "/* no-mistakes-disable-next-line example */ run();",
        "/* no-mistakes-disable-next-line example */ }",
        "{/* no-mistakes-disable-next-line example */} <b />",
    ] {
        let source = format!("{above}\nquery(\n");
        assert_eq!(
            written_disable_directive(&source, Some(2), "example"),
            None,
            "{above}"
        );
    }
}

#[test]
fn a_list_ends_at_its_reason() {
    for (part, listed) in [
        ("a-rule", &[][..]),
        ("a-rule, b-rule", &["b-rule"]),
        (
            "a-rule,b-rule , c-rule, -- d-rule, e-rule",
            &["b-rule", "c-rule"],
        ),
        ("a-rule, b-rule: slow, flaky", &["b-rule"]),
        ("a-rule: slow, flaky", &[]),
        ("a-rule slow, flaky", &[]),
        ("a-rule, because it is slow, flaky", &[]),
        ("a-rule, b-rule, because it is slow", &["b-rule"]),
    ] {
        assert_eq!(listed_rules(part).collect::<Vec<_>>(), listed, "{part}");
    }
}
