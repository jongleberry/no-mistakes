use super::check_json_impl;
use crate::options::test_json_arg;
use serde_json::{json, Value};
use std::path::Path;

#[test]
fn check_legacy_ownerless_recovery_matches_standalone_and_batched_analyze_project() {
    let base = no_mistakes_invocation::RepoPath::resolve_native_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        Path::new("../../test-cases/check-baseline/partial-coverage-preservation"),
    );
    for (dir, config, tsconfig, expected_stale) in [
        ("legacy-ownerless-fixed", None, None, 1),
        ("legacy-builder", None, None, 1),
        (
            "forced-tsconfig-alias",
            Some("caller-excluded.yml"),
            Some("tsconfig.ci.json"),
            0,
        ),
    ] {
        let root = no_mistakes_invocation::RepoPath::resolve_native_path(&base, Path::new(dir));
        let mut opts = json!({"root": root});
        let mut batch = json!({"root": root, "reports": [{"type": "check"}]});
        if let Some(cfg) = config {
            opts["config"] = json!(cfg);
            batch["config"] = json!(cfg);
        }
        if let Some(ts) = tsconfig {
            opts["tsconfig"] = json!(ts);
            batch["tsconfig"] = json!(ts);
        }
        let standalone: Value =
            serde_json::from_str(&check_json_impl(test_json_arg(opts.to_string())).unwrap())
                .unwrap();
        let batched: Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(test_json_arg(batch.to_string()))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(batched["reports"][0]["result"], standalone, "{dir}");
        assert_eq!(
            standalone["baselineRatchet"]["stale"]
                .as_array()
                .unwrap()
                .len(),
            expected_stale,
            "{dir}: {standalone}"
        );
    }
}

#[test]
fn check_mixed_live_and_offline_batch_preserves_offline_catalog_coverage() {
    let root = no_mistakes_invocation::RepoPath::resolve_native_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        Path::new(
            "../../test-cases/check-baseline/partial-coverage-preservation/mixed-live-offline-catalog",
        ),
    );
    let standalone: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(json!({"root": root}).to_string())).unwrap(),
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

    const CONNECTION_ENV: &str = "NO_MISTAKES_TEST_POSTGRES_URL";
    if std::env::var_os(CONNECTION_ENV).is_none() {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must provide {CONNECTION_ENV}"
        );
        return;
    }
    let batch: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({
                "root": root,
                "reports": [
                    {"type": "check"},
                    {"type": "check", "connectionEnv": CONNECTION_ENV}
                ]
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        batch["reports"][0]["result"], standalone,
        "offline report in a mixed live/offline batch must match standalone offline catalog coverage: {batch}"
    );
    assert_eq!(
        batch["reports"][1]["result"]["baselineRatchet"]["stale"],
        json!([]),
        "live report in a mixed batch must preserve saved JSON-catalog allowances: {batch}"
    );
}
