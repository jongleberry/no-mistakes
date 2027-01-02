use super::read;

#[test]
fn argument_text_truncation_stops_before_multibyte_characters() {
    let read = read("utf8-arguments.mjs");
    for arguments in read.provenance().arg_text.values() {
        assert_eq!(arguments.len(), 1);
        assert_eq!(arguments.capacity(), 1);
        assert!(arguments[0].text.capacity() <= 80);
    }
    let mut texts = read
        .provenance()
        .arg_text
        .values()
        .map(|arguments| arguments[0].text.as_str())
        .collect::<Vec<_>>();
    texts.sort_unstable();
    assert_eq!(
        texts,
        [
            format!("\"{}", "a".repeat(78)),
            format!("\"{}", "b".repeat(77))
        ]
    );
    assert!(texts.iter().all(|text| text.len() <= 80));
}

#[test]
fn display_marks_only_truncated_arguments_and_preserves_path_facts() {
    let read = read("display-arguments.mjs");
    let paths = read.provenance();
    let arguments = paths
        .display_arguments(&read.source, 0, "<unknown>.globSync")
        .unwrap();
    assert_eq!(arguments[0], Some(format!("\"{}é\"", "a".repeat(76))));
    assert_eq!(arguments[1], Some(format!("\"{}…", "b".repeat(78))));
    assert_eq!(paths.arg_text[&0][0].text, "\"node:fs\"");
    assert!(paths.display_arguments(&read.source, 0, "other").is_none());
}
