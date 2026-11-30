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

#[test]
fn queue_transaction_dynamic_member_callbacks_are_unanalyzable() {
    use super::{assert_saved_fixture_report, rules_path, RULE};

    let root = rules_path(RULE, "fixture", "dynamic-members");
    let reports = assert_saved_fixture_report(
        "queue_no_enqueue_in_transaction_dynamic_members",
        &[(
            "dynamic_members",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let findings = reports["dynamic_members"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_escape_rows(
        findings,
        "src/index.ts",
        &[8, 9, 11, 12, 13, 14, 25, 36, 60, 70, 71, 72],
    );
    assert_escape_rows(findings, "src/builtin-helpers.ts", &[9, 18, 19, 20]);
    assert_escape_rows(findings, "src/helper-paths.ts", &[12, 21, 22]);
    assert_escape_rows(findings, "src/unresolved-helpers.ts", &[10, 33, 35, 36]);
}
