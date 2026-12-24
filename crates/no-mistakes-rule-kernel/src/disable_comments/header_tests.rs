use super::scan_file_directives;

fn line(source: &str) -> Option<u32> {
    scan_file_directives(source, |_, part| part.starts_with("example"))
}

#[test]
fn a_document_start_before_the_directive_is_part_of_the_header() {
    for (source, expected) in [
        (
            "---\n# no-mistakes-disable-file example: x\na: 1\n",
            Some(2),
        ),
        (
            "# Note\n---\n# no-mistakes-disable-file example: x\na: 1\n",
            Some(3),
        ),
        (
            "---\n-- no-mistakes-disable-file example: x\nSELECT 1;\n",
            Some(2),
        ),
        (
            "---\na: 1\n---\n# no-mistakes-disable-file example: x\n",
            None,
        ),
        (
            "# Note\n---\na: 1\n---\n<!-- no-mistakes-disable-file example -->\n",
            None,
        ),
        ("a: 1\n---\n# no-mistakes-disable-file example: x\n", None),
    ] {
        assert_eq!(line(source), expected, "{source:?}");
    }
}

#[test]
fn front_matter_only_lets_an_html_comment_through() {
    for (source, expected) in [
        (
            "---\ntitle: A\n---\n\n<!-- no-mistakes-disable-file example -->\n",
            Some(5),
        ),
        (
            "---\n---\n<!-- no-mistakes-disable-file example -->\n",
            Some(3),
        ),
        (
            "---\ntitle: A\n...\n<!-- no-mistakes-disable-file example -->\n",
            Some(4),
        ),
        (
            "---\ntitle: A\n---\n// no-mistakes-disable-file example\n",
            None,
        ),
        (
            "---\ntitle: A\n---\nProse.\n<!-- no-mistakes-disable-file example -->\n",
            None,
        ),
        (
            "---\ntitle: A\n<!-- no-mistakes-disable-file example -->\n",
            None,
        ),
    ] {
        assert_eq!(line(source), expected, "{source:?}");
    }
}
