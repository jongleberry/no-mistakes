use super::{check_json_impl, write_check_baseline_json_impl};
use crate::options::test_json_arg;
use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn check_baseline_writer_and_batched_check_share_the_cli_contract() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline");
    let root = no_mistakes::test_support::materialize_saved_fixture(&fixtures.join("initial"));
    let options = json!({"root": root.path()});
    let written: Value = serde_json::from_str(
        &write_check_baseline_json_impl(test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    assert_eq!(written["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(written["baselineRatchet"]["new"], json!([]));
    assert!(root.path().join(".no-mistakes/.baseline.json").is_file());

    let root = fixtures.join("current");
    let standalone: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(json!({"root": root}).to_string())).unwrap(),
    )
    .unwrap();
    let batched: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batched["reports"][0]["result"], standalone);
    assert!(!standalone["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn check_baseline_without_enabled_checks_does_not_report_stale_debt() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline/current");
    let config = "baseline-without-checks.yml";
    let options = test_json_arg(json!({"root": root, "config": config}).to_string());
    let batched: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({"root": root, "config": config, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let standalone: Value =
        serde_json::from_str(&check_json_impl(options.clone()).unwrap()).unwrap();
    assert_eq!(batched["reports"][0]["result"], standalone);
    assert_eq!(standalone["baselineRatchet"]["stale"], json!([]));
    let error = write_check_baseline_json_impl(options).unwrap_err();
    assert!(error
        .reason
        .contains("cannot write the check baseline without enabled checks"));
}

#[test]
fn check_baseline_reports_stale_sites_after_complete_empty_discovery() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/empty-discovery");
    let standalone: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(json!({"root": root}).to_string())).unwrap(),
    )
    .unwrap();
    let batched: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batched["reports"][0]["result"], standalone);
    assert_eq!(
        standalone["baselineRatchet"]["stale"][0]["file"],
        "src/deleted.ts"
    );
}

#[test]
fn check_baseline_preserves_sql_entries_with_only_advisory_checks() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline/current");
    let config = "baseline-advisory-only.yml";
    let standalone: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(
            json!({"root": root, "config": config}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let batched: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({"root": root, "config": config, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batched["reports"][0]["result"], standalone);
    let stale = standalone["baselineRatchet"]["stale"].as_array().unwrap();
    assert_eq!(stale.len(), 1, "{standalone}");
    assert_eq!(stale[0]["kind"], "advisory:no-empty-or-comments-only-files");
}

#[test]
fn check_resolves_runtime_table_column_types() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-transformed-uuid-predicates/fixture/runtime-tables",
    );
    let options = test_json_arg(json!({"root": root}).to_string());
    let report: Value = serde_json::from_str(&check_json_impl(options).unwrap()).unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2);
    assert_eq!(advisories[0]["line"], 2);
    assert!(advisories[0]["message"]
        .as_str()
        .unwrap()
        .ends_with("unobserved-runtime-index-inventory"));
    assert_eq!(advisories[1]["line"], 3);
    assert!(advisories[1]["message"]
        .as_str()
        .unwrap()
        .ends_with("unresolved-column-owner"));
    assert_eq!(
        report["rules"][0]["target"],
        "sensor_readings_202401.sensor_number"
    );
}

#[test]
fn check_runtime_uuid_sibling_equality_keeps_index_uncertainty() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-transformed-uuid-predicates/fixture/runtime-tables",
    );
    let options =
        test_json_arg(json!({"root": root, "config": root.join("sibling.yml")}).to_string());
    let report: Value = serde_json::from_str(&check_json_impl(options).unwrap()).unwrap();
    assert_eq!(report["rules"], json!([]));
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 1);
    assert_eq!(advisories[0]["line"], 4);
    assert!(advisories[0]["message"]
        .as_str()
        .unwrap()
        .ends_with("unobserved-runtime-index-inventory"));
}

#[test]
fn write_check_baseline_supports_allow_growth_and_check_rejects_it() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline");
    let root = no_mistakes::test_support::materialize_saved_fixture(&fixtures.join("current"));

    let rejected = check_json_impl(test_json_arg(
        json!({"root": root.path(), "allowGrowth": true}).to_string(),
    ))
    .unwrap_err();
    assert!(
        rejected
            .reason
            .contains("allowGrowth requires writeCheckBaseline"),
        "{rejected}"
    );

    let default_write: Value = serde_json::from_str(
        &write_check_baseline_json_impl(test_json_arg(json!({"root": root.path()}).to_string()))
            .unwrap(),
    )
    .unwrap();
    assert!(default_write["baselineRatchet"].get("growth").is_none());
    assert!(!default_write["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .is_empty());

    let fresh = no_mistakes::test_support::materialize_saved_fixture(&fixtures.join("current"));
    let grown: Value = serde_json::from_str(
        &write_check_baseline_json_impl(test_json_arg(
            json!({"root": fresh.path(), "allowGrowth": true}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(grown["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(grown["baselineRatchet"]["new"], json!([]));
    assert_eq!(grown["baselineRatchet"]["stale"], json!([]));
    assert_eq!(
        grown["baselineRatchet"]["growth"].as_array().unwrap().len(),
        3,
        "{grown}"
    );
    let verified: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(json!({"root": fresh.path()}).to_string())).unwrap(),
    )
    .unwrap();
    assert_eq!(verified["baselineRatchet"]["new"], json!([]));
    assert_eq!(verified["baselineRatchet"]["stale"], json!([]));
}

#[test]
fn check_legacy_ownerless_recovery_matches_standalone_and_batched_analyze_project() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/partial-coverage-preservation");
    for (dir, config, tsconfig, expected_stale) in [
        ("legacy-ownerless-fixed", None, None, 1),
        (
            "forced-tsconfig-alias",
            Some("caller-excluded.yml"),
            Some("tsconfig.ci.json"),
            0,
        ),
    ] {
        let root = base.join(dir);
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
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        std::path::Path::new(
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
