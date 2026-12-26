// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

#[test]
fn changed_playwright_setup_overlapping_configs_keep_confirmed_edges() {
    check_consumers("parent.yml", "start/seed.spec.ts", "high");
}

#[test]
fn changed_playwright_setup_opaque_storage_reader_reaches_possible_dependents() {
    check_consumers("opaque.yml", "state.json", "low");
}

fn check_consumers(config: &str, path: &str, confidence: &str) {
    let root = fixture("grebe-projects");
    for mut args in [
        vec!["tests", "plan", "--changed-file", path],
        vec!["tests", "plan", "--entrypoint", path],
        vec!["tests", "impact", path],
    ] {
        args.extend([
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 2, "{plan}");
        assert_eq!(selected[1]["test_file"], "start/seed.spec.ts");
        let bay = &selected[0];
        assert_eq!(bay["test_file"], "coast/bay.spec.ts");
        assert_eq!(bay["confidence"], confidence);
        let via = if confidence == "high" {
            json!(["playwright-project-dependency"])
        } else {
            json!([
                "playwright-storage-state",
                "possible-playwright-project-dependency"
            ])
        };
        assert_eq!(bay["reasons"][0]["via"], via);
    }
}
