use no_mistakes::codebase::rules::tsconfig_gate_coverage::{
    is_tsconfig_path, prepare_project_source_inputs, RULE_ID,
};
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[test]
fn tsconfig_gate_adapter_and_cli_preserve_contracts() {
    let repo_root = normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let missing_ci = repo_root.join("fixtures/rules/tsconfig-gate-coverage/missing-ci");

    let cli_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&missing_ci)
        .args(["--format", "json", "--jobs", "1"])
        .output()
        .expect("run no-mistakes check on missing-ci fixture");
    assert_eq!(cli_output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&cli_output.stdout).unwrap();
    assert_eq!(
        report,
        serde_json::json!({
            "advisories": [],
            "codebase": [],
            "integration": [],
            "queues": [],
            "react": [],
            "rules": [{
                "file": "tools/tsconfig.tools.json",
                "line": 1,
                "message": "tools/tsconfig.tools.json: tsconfig has no CI typecheck registration; add a static `tsc --noEmit --project tools/tsconfig.tools.json` command to a configured workflow, or add a reasoned `allowProjects` entry",
                "rule": RULE_ID,
                "target": "ci-typecheck",
            }],
            "warnings": [],
        })
    );

    assert!(is_tsconfig_path("tools/tsconfig.tools.json"));
    assert!(!is_tsconfig_path("node_modules/pkg/tsconfig.json"));
    let snapshot = VisiblePathSnapshot::new(&missing_ci);
    let tracked = snapshot.paths_for(&missing_ci);
    let sources = snapshot.source_store_for(&missing_ci);
    let prepared = prepare_project_source_inputs(
        &missing_ci,
        &tracked,
        &sources,
        &IndexedWorkspaceMap::default(),
    );
    assert_eq!(
        prepared.keys().cloned().collect::<Vec<_>>(),
        vec!["app/tsconfig.json", "tools/tsconfig.tools.json"]
    );
    assert_eq!(
        prepared.get("tools/tsconfig.tools.json"),
        Some(&BTreeSet::from(["tools/tsconfig.tools.json".to_string()]))
    );
}
