use super::written_disable_directive;
use crate::disable_comments::DisableDirective;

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
