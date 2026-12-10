use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    no_mistakes::invocation::RepoPath::parse(
        "test-cases/codebase-analysis/postgres-catalog-supplement/fixture",
    )
    .unwrap()
    .to_os_path(workspace)
}

#[test]
fn postgres_supplement_legacy_view_index_check_json_snapshot() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_legacy_view_index",
        &[(
            "legacy_index",
            root.clone(),
            root.join("legacy-view-index.yml"),
        )],
        &[],
        &[],
    );
    assert_eq!(reports["legacy_index"]["exitCode"], 0);
    assert_eq!(
        reports["legacy_index"]["report"]["rules"],
        serde_json::json!([])
    );
}

#[test]
fn postgres_supplement_unprojected_view_comment_check_json_snapshot() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_unprojected_view_comment",
        &[(
            "removed_comment",
            root.clone(),
            root.join("unprojected-view-comment.yml"),
        )],
        &[],
        &[],
    );
    let result = &reports["removed_comment"];
    assert_eq!(result["exitCode"], 1);
    assert_eq!(
        result["report"]["rules"][0]["target"],
        serde_json::json!("view:account_ids")
    );
    assert!(result["report"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning
                .as_str()
                .unwrap_or_default()
                .contains("view:public.account_ids (comment)")
        }));
}

#[test]
fn postgres_supplement_shape_checks_require_proven_view_presence() {
    let root = fixture().join("uncertain-view-presence");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_uncertain_view_presence",
        &[
            ("static", root.clone(), root.join("static.yml")),
            ("supplement", root.clone(), root.join("supplement.yml")),
        ],
        &[],
        &[],
    );
    for (mode, expected) in [
        ("static", ["materialized-view:legacy_summary"].as_slice()),
        (
            "supplement",
            [
                "materialized-view:legacy_summary",
                "materialized-view:observed_summary",
            ]
            .as_slice(),
        ),
    ] {
        let result = &reports[mode];
        assert_eq!(result["exitCode"], 1);
        let findings = result["report"]["rules"].as_array().unwrap();
        for rule in ["postgres-object-naming", "postgres-required-comments"] {
            let targets: Vec<_> = findings
                .iter()
                .filter(|finding| finding["rule"] == rule)
                .map(|finding| finding["target"].as_str().unwrap())
                .collect();
            assert_eq!(targets, expected, "{mode}: {rule}");
        }
    }
}
