#[test]
fn invalid_escapes_never_become_literal_text() {
    let source = crate::source::tests::fixture("truncated-escape-value.txt");
    for invalid in source.lines() {
        assert!(super::decode(invalid).is_none(), "{invalid}");
    }
}
