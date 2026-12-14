use no_mistakes::ci::{env_report, impact_report};
use no_mistakes::codebase::ci_graph::{analyze_env, analyze_impact, discover_workflow_files, load};
use no_mistakes::codebase::ci_workflows::PreparedWorkflowTopologyInputs;
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes::codebase::workflow_topology::load_workflow_topology;
use no_mistakes::config::v2::load_v2_config;
use no_mistakes::config::v2::schema::CiConfig;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn workflow_topology_adapters_and_cli_preserve_contracts() {
    let repo_root = normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let needs_basic = repo_root.join("test-cases/workflow-topology/needs-basic");

    let cli_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["ci", "topology", "--root"])
        .arg(&needs_basic)
        .args(["--format", "json"])
        .output()
        .expect("run no-mistakes ci topology");
    assert_eq!(cli_output.status.code(), Some(0));
    let topology_json: serde_json::Value = serde_json::from_slice(&cli_output.stdout).unwrap();
    assert_eq!(topology_json["schemaVersion"], 1);
    assert_eq!(topology_json["edges"].as_array().map(Vec::len), Some(2));
    let direct_topology = load_workflow_topology(&needs_basic, &CiConfig::default(), &[]);
    assert_eq!(direct_topology.edges.len(), 2);

    let triggers_root = repo_root.join("test-cases/ci-graph/triggers");
    let set = load(&triggers_root, &CiConfig::default());
    let impact = analyze_impact(&set, &["src/index.ts".to_string()]);
    assert!(!impact.workflows.is_empty());
    assert!(!discover_workflow_files(&triggers_root, &CiConfig::default()).is_empty());
    let cli_impact = impact_report(&triggers_root, None, &[PathBuf::from("src/index.ts")]).unwrap();
    assert!(!cli_impact.workflows.is_empty());

    let env_root = repo_root.join("test-cases/ci-graph/env");
    let env_report_direct = analyze_env(&env_root, &CiConfig::default(), "CIGRAPH_STEP_VAR");
    assert_eq!(env_report_direct.files.len(), 1);
    let cli_env = env_report(&env_root, None, "CIGRAPH_STEP_VAR").unwrap();
    assert_eq!(cli_env.files.len(), 1);

    let secret_root = repo_root.join("fixtures/ci-prepared-secret-inventory");
    let config = load_v2_config(&secret_root, Some(&secret_root.join("inventory.yml"))).unwrap();
    let snapshot = VisiblePathSnapshot::new(&secret_root);
    let sources = snapshot.source_store_for(&secret_root);
    let prepared =
        PreparedWorkflowTopologyInputs::for_config(&secret_root, &config, &snapshot, &sources)
            .expect("workflow-topology-policy prepares workflow inputs");
    assert!(!prepared.topology().workflows.is_empty());
    assert!(!prepared.actions.documents.is_empty());
}

#[test]
fn workflow_topology_edits_route_to_crate_and_contract_without_workspace_fallback() {
    let repo_root = normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let cargo_checks = |file: &str| {
        let args = no_mistakes::impacted_checks::ImpactedChecksArgs {
            files: vec![file.into()],
            root: repo_root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            changed_file: Vec::new(),
            changed_files: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            diff_content: None,
            format: None,
            json: false,
            environment: "pre-push".to_string(),
            generic_only: true,
            skip_always: false,
            timings: false,
            diagnose_empty: false,
        };
        let report = no_mistakes::impacted_checks::generate_impacted_checks(&args).unwrap();
        assert!(!report.fallback_triggered, "{file}");
        let mut names: Vec<String> = report
            .checks
            .into_iter()
            .filter(|check| check.command.first().map(String::as_str) == Some("cargo"))
            .map(|check| check.name)
            .collect();
        names.sort();
        names
    };
    for file in [
        "crates/no-mistakes-workflow-topology/src/workflow_topology/builder.rs",
        "crates/no-mistakes-workflow-topology/src/ci_graph/mod.rs",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec![
                "rust-workflow-topology-contract",
                "rust-workflow-topology-validation",
            ],
            "{file}"
        );
    }
    assert_eq!(
        cargo_checks("crates/no-mistakes/tests/workflow_topology_contract.rs"),
        vec!["rust-workflow-topology-contract"]
    );
}
