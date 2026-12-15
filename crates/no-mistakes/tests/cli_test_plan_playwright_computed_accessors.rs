// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-runner/playwright-computed-accessors/fixture"),
    )
}

fn run_plan(args: &[&str]) -> serde_json::Value {
    let output = run(args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "command failed ({args:?}):\nstderr: {stderr}\nstdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|err| panic!("invalid JSON ({err}): {}", stdout(&output)))
}

#[test]
fn computed_directory_accessors_preserve_uncertainty_in_test_plans() {
    let root = fixture_root();
    let root_str = root.to_str().unwrap();

    for config in [
        ".project-computed.yml",
        ".root-computed-inherited.yml",
        ".root-computed-empty.yml",
    ] {
        let plan = run_plan(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "root/leak.spec.ts",
            "--format",
            "json",
        ]);
        assert_eq!(plan["fallback_triggered"], true, "{config}: {plan}");
        assert!(
            plan["selected_tests"].as_array().unwrap().is_empty(),
            "{config}: {plan}"
        );

        let strict = run(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "root/leak.spec.ts",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(strict.status.code(), Some(2), "{config}");
        assert!(strict.stdout.is_empty(), "{config}");
        assert!(
            String::from_utf8_lossy(&strict.stderr)
                .contains("Cannot determine all Playwright projects"),
            "{config}: {}",
            String::from_utf8_lossy(&strict.stderr)
        );
    }

    for config in [".project-computed.yml", ".root-computed-inherited.yml"] {
        let sibling = run_plan(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "sibling/ok.spec.ts",
            "--format",
            "json",
        ]);
        assert_eq!(
            sibling["selected_tests"][0]["test_file"], "sibling/ok.spec.ts",
            "{config}: {sibling}"
        );
    }

    for config in [".project-computed-settled.yml", ".root-computed-settled.yml"] {
        let plan = run_plan(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "settled/ok.spec.ts",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(plan["fallback_triggered"], false, "{config}: {plan}");
        assert_eq!(
            plan["warnings"],
            serde_json::json!([]),
            "{config}: {plan}"
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "settled/ok.spec.ts",
            "{config}: {plan}"
        );
    }
}
