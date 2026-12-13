use super::*;

#[test]
fn mixed_live_and_offline_batch_preserves_offline_catalog_coverage() {
    let root = no_mistakes_invocation::RepoPath::resolve_native_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        Path::new(
            "../../test-cases/check-baseline/partial-coverage-preservation/mixed-live-offline-catalog",
        ),
    );
    let standalone: Value = serde_json::from_str(
        &crate::check_json_impl(crate::options::test_json_arg(
            serde_json::json!({"root": root}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let stale_kinds: Vec<_> = standalone["baselineRatchet"]["stale"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        stale_kinds,
        vec![
            "advisory:postgres-required-comments",
            "advisory:postgres-table-shape",
        ],
        "{standalone}"
    );

    let options: AnalyzeProjectOptions = serde_json::from_value(serde_json::json!({
        "root": root,
        "reports": [
            {"type": "check"},
            {"type": "check", "connectionEnv": "SAMPLE_DB_URL"}
        ]
    }))
    .unwrap();
    let context = AnalyzeProjectContext::prepare(&options).unwrap();
    let offline: Value = serde_json::from_str(
        context
            .project_report(&options.reports[0], &options)
            .unwrap()
            .get(),
    )
    .unwrap();
    assert_eq!(
        offline, standalone,
        "offline report in a mixed live/offline batch must match standalone offline catalog coverage"
    );
}
