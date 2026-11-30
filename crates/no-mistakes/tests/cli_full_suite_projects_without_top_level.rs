use std::path::PathBuf;
use std::process::{Command, Output};

fn fixture(framework: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/full-suite-projects-without-top-level")
        .join(framework)
}

fn run(args: &[&str], root: &PathBuf) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .arg("--root")
        .arg(root)
        .output()
        .expect("no-mistakes should run")
}

// v0.109.124 loaded these configs and ignored the entry because no top-level
// project owns it; its `tests plan` output for each fixture is the values asserted
// here. See docs/configuration/test-plan.md.
#[test]
fn projects_entry_without_top_level_project_loads_warns_and_is_ignored() {
    for (framework, project, changed) in [
        ("dotnet", "dotnet-clients", "Clients.sln"),
        ("swift", "swift-clients", "core/Package.swift"),
    ] {
        let root = fixture(framework);

        let resolved = run(&["config", "resolve"], &root);
        assert!(resolved.status.success(), "{framework} config resolve");
        let report: serde_json::Value = serde_json::from_slice(&resolved.stdout).unwrap();
        assert_eq!(report["fullSuiteTriggers"], serde_json::json!([]));
        let stderr = String::from_utf8_lossy(&resolved.stderr);
        assert!(
            stderr.contains(&format!(
                "`testPlan.{framework}.fullSuiteTriggers.projects.{project}` has no top-level `projects.{project}`"
            )),
            "{framework}: {stderr}"
        );

        let plan = run(
            &[
                "tests",
                "plan",
                framework,
                "--changed-file",
                changed,
                "--json",
            ],
            &root,
        );
        assert!(plan.status.success(), "{framework} tests plan");
        let plan: serde_json::Value = serde_json::from_slice(&plan.stdout).unwrap();
        assert_eq!(plan["selected_tests"], serde_json::json!([]), "{framework}");
        assert_eq!(plan["fallback_triggered"], false, "{framework}: {plan}");
        assert_eq!(
            plan["fallback_reason"],
            serde_json::Value::Null,
            "{framework}"
        );
    }
}
