use super::{assert_saved_fixture_report, coverage_scoping_root};

#[test]
fn comment_cascades_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("comment-bindings");
    let cases = [
        "role-drop",
        "column-drop",
        "removed-column-drop",
        "removed-column-restrict",
        "removed-column-other",
        "temp-drop",
        "other-drop",
        "fresh-drop",
        "explicit-drop",
        "unknown-drop",
        "repeat",
        "repeat-role",
        "repeat-unknown",
        "ambiguous-drop",
        "recreated-drop",
        "recreated-qualified-drop",
        "new-schema-drop",
        "removed-again",
        "guard-column",
        "guard-table",
        "guard-fresh",
        "guard-after-drop",
        "discard",
        "empty",
        "empty-role",
        "temp-repeat",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let output = assert_saved_fixture_report("comment_cascades", &cases, &[], &[]);
    for (case, _, _) in cases {
        let report = &output[case];
        if matches!(case, "other-drop" | "fresh-drop") || !case.ends_with("-drop") {
            assert_eq!(report["exitCode"], 0, "{case}: {report}");
        } else {
            let rules = report["report"]["rules"].as_array().unwrap();
            assert_eq!(rules.len(), 1, "{case}: {report}");
            assert_eq!(rules[0]["target"], "unanalyzable");
            assert!(rules[0]["sourceLine"]
                .as_str()
                .unwrap()
                .starts_with("DROP TABLE"));
        }
    }
}

#[test]
fn complete_catalog_comment_overlay_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("comment-overlay");
    let cases = [
        ("complete", root.clone(), root.join("check.yml")),
        ("replacement", root.clone(), root.join("replacement.yml")),
    ];
    let output = assert_saved_fixture_report("comment_overlay", &cases, &[], &[]);
    let rules = output["complete"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{output}");
    assert_eq!(rules[0]["target"], "column:parcels.removed");
    let rules = output["replacement"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "{output}");
    assert_eq!(rules[0]["target"], "column:parcels.added");
    assert_eq!(rules[1]["target"], "column:parcels.inherited");
}
