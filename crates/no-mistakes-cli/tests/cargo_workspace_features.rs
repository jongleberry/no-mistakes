// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use super::{cargo_workspace_fixture, plan_cargo_in};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    cargo_workspace_fixture()
        .parent()
        .unwrap()
        .with_file_name(name)
}

#[test]
fn workspace_features_follow_the_resolver() {
    for (workspace, file, expected) in [
        (
            "cargo-unified",
            "kit/tests/serde.rs",
            "--features base,serde --test serde",
        ),
        (
            "cargo-unified",
            "kit/tests/dev.rs",
            "--features dev --test dev",
        ),
        (
            "cargo-unified",
            "kit/src/gated.rs",
            "--features serde --lib -- gated::",
        ),
        (
            "cargo-unified",
            "kit/tests/forwarded.rs",
            "--features forwarded --test forwarded",
        ),
        (
            "cargo-unified",
            "kit/src/alternative.rs",
            "--lib -- choice::",
        ),
        (
            "cargo-unified",
            "kit/src/inline.rs",
            "--features dev --lib -- inline::",
        ),
        ("cargo-unified", "kit/tests/basic.rs", "--test basic"),
        (
            "cargo-resolver-one",
            "kit/tests/combined.rs",
            "--features host,other --test combined",
        ),
    ] {
        let plan = plan_cargo_in(&fixture(workspace), &["--changed-file", file]);
        let targets = plan["execution_targets"].as_array().unwrap();
        assert_eq!(targets.len(), 1, "{plan:#}");
        let args = targets[0]["runner_args"].as_array().unwrap();
        let package = if workspace == "cargo-unified" {
            "core-kit"
        } else {
            "kit"
        };
        assert_eq!(
            args.iter()
                .map(|v| v.as_str().unwrap())
                .collect::<Vec<_>>()
                .join(" "),
            format!("--manifest-path kit/Cargo.toml -p {package} {expected}")
        );
    }
}

#[test]
fn disabled_features_explain_the_omission() {
    for (file, feature) in [
        ("kit/tests/build.rs", "build"),
        ("kit/tests/unused.rs", "unused"),
        ("kit/tests/unused/helper.rs", "unused"),
        ("kit/src/disabled.rs", "unused"),
        ("kit/src/dormant.rs", "unused"),
    ] {
        let plan = plan_cargo_in(&fixture("cargo-unified"), &["--changed-file", file]);
        assert_eq!(plan["selected_tests"], serde_json::json!([]), "{plan:#}");
        let warning = &plan["warnings"][0];
        assert_eq!(warning["type"], "cargo-target-unresolved");
        assert_eq!(warning["file"], file);
        assert!(warning["message"]
            .as_str()
            .unwrap()
            .contains(&format!("`{feature}`")));
    }
}
