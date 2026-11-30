pub(super) fn assert_handle_escapes(findings: &[serde_json::Value]) {
    for (file, lines) in [
        ("src/local-helper-members.ts", &[30, 31, 33][..]),
        ("src/publisher-escape-argument.ts", &[21, 22, 23]),
        ("src/publisher-escape-callback.ts", &[15]),
        ("src/publisher-escape-data-assign.ts", &[]),
        ("src/publisher-escape-generator.ts", &[13]),
        ("src/publisher-escape-mutable-alias.ts", &[18]),
        ("src/publisher-escape-return.ts", &[8, 13, 22]),
        ("src/publisher-escape-storage.ts", &[10, 18, 24]),
    ] {
        assert_escape_rows(findings, file, lines);
    }
}

fn assert_escape_rows(findings: &[serde_json::Value], file: &str, expected: &[u64]) {
    let mut lines: Vec<_> = findings
        .iter()
        .filter(|finding| finding["file"] == file)
        .map(|finding| {
            assert_eq!(finding["target"], "unanalyzable");
            finding["line"].as_u64().unwrap()
        })
        .collect();
    lines.sort_unstable();
    lines.dedup();
    assert_eq!(lines, expected, "{file}");
}
