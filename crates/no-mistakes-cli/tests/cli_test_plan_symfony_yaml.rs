// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common;
use common::{fixture, run, stdout};

fn plan(root: &std::path::Path, changed: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "test",
        "plan",
        "--full-suite-threshold=off",
        "php",
        "--root",
        root.to_str().unwrap(),
    ];
    for file in changed {
        args.push("--changed-file");
        args.push(*file);
    }
    args.push("--json");
    let output = run(&args);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn unaccounted_warning(plan: &serde_json::Value, file: &str) -> bool {
    plan["warnings"].as_array().unwrap().iter().any(|warning| {
        warning["type"] == "unaccounted-change" && warning["file"] == file
    })
}

#[test]
fn symfony_test_fixture_yaml_warns_when_no_test_accounts_for_it() {
    let root = fixture("php-symfony-yaml-unaccounted");
    let plan = plan(&root, &["tests/value.yaml"]);

    assert!(
        unaccounted_warning(&plan, "tests/value.yaml"),
        "{plan}"
    );
}

#[test]
fn symfony_service_container_yaml_has_no_unaccounted_warning() {
    let root = fixture("php-symfony-yaml-unaccounted");

    for service_file in ["config/services.yaml", "config/imported.yaml"] {
        let plan = plan(&root, &[service_file]);
        assert!(
            plan["unaccounted_changed_files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|file| file == service_file),
            "{service_file} must exercise the unaccounted-warning path: {plan}"
        );
        assert!(
            !unaccounted_warning(&plan, service_file),
            "{service_file}: {plan}"
        );
    }
}

#[test]
fn symfony_all_environment_service_container_yaml_has_no_unaccounted_warning() {
    let root = fixture("php-symfony-yaml-all");

    for service_file in ["config/services.yaml", "config/imported.yaml"] {
        let plan = plan(&root, &["src/EmptyWorker.php", service_file]);
        assert_eq!(
            plan["fallback_triggered"], true,
            "all-environment plan must exercise the early path: {plan}"
        );
        assert!(
            plan["unaccounted_changed_files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|file| file == service_file),
            "{service_file} must exercise the unaccounted-warning path: {plan}"
        );
        assert!(
            !unaccounted_warning(&plan, service_file),
            "{service_file}: {plan}"
        );
    }
}
