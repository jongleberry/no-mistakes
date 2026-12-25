use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/process-wrapped-folder-flag")
}

fn process_deps_json(file: &str) -> Value {
    let root = fixture_root();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "dependencies",
            file,
            "--root",
            root.to_str().unwrap(),
            "--relationship",
            "process",
            "--format",
            "json",
        ])
        .output()
        .expect("run no-mistakes");
    assert!(
        output.status.success(),
        "no-mistakes dependencies {file} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    serde_json::from_slice(&output.stdout).expect("parse json output")
}

fn linked_paths(json: &Value) -> Vec<String> {
    json["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["path"].as_str().map(str::to_string))
        .collect()
}

fn unreadable_diagnostics(json: &Value) -> Vec<&Value> {
    json["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["kind"] == "unreadable-launch-folder")
        .collect()
}

#[test]
fn wrapped_folder_flags_link_moved_file_and_twins_link_root_file() {
    for stem in [
        "wrapped-cross-env",
        "wrapped-dotenv",
        "wrapped-env",
        "wrapped-npx",
        "wrapped-nice",
        "wrapped-time",
        "wrapped-timeout",
        "wrapped-after-operator",
    ] {
        let moved = process_deps_json(&format!("{stem}.mts"));
        assert_eq!(linked_paths(&moved), vec!["app/server.mjs"], "{stem}");
        assert!(unreadable_diagnostics(&moved).is_empty(), "{stem}");

        let twin = process_deps_json(&format!("{stem}-twin.mts"));
        assert_eq!(linked_paths(&twin), vec!["server.mjs"], "{stem}-twin");
        assert!(unreadable_diagnostics(&twin).is_empty(), "{stem}-twin");

        let unreadable = process_deps_json(&format!("{stem}-unreadable.mts"));
        assert!(
            linked_paths(&unreadable).is_empty(),
            "{stem}-unreadable linked {:?}",
            linked_paths(&unreadable)
        );
        assert_eq!(
            unreadable_diagnostics(&unreadable).len(),
            1,
            "{stem}-unreadable diagnostics: {:?}",
            unreadable["diagnostics"]
        );
    }

    let unlisted = process_deps_json("wrapped-unlisted.mts");
    assert_eq!(linked_paths(&unlisted), vec!["app/server.mjs"]);
    assert!(unreadable_diagnostics(&unlisted).is_empty());

    let unlisted_unreadable = process_deps_json("wrapped-unlisted-unreadable.mts");
    assert!(linked_paths(&unlisted_unreadable).is_empty());
    assert_eq!(unreadable_diagnostics(&unlisted_unreadable).len(), 1);

    for file in [
        "wrapped-after-cd.mts",
        "wrapped-cd-path-arg.mts",
        "wrapped-pushd-after.mts",
    ] {
        let after_cd = process_deps_json(file);
        assert!(linked_paths(&after_cd).is_empty(), "{file}");
        assert_eq!(unreadable_diagnostics(&after_cd).len(), 1, "{file}");
    }

    let cd_non_script = process_deps_json("wrapped-cd-non-script.mts");
    assert!(linked_paths(&cd_non_script).is_empty());
    assert!(unreadable_diagnostics(&cd_non_script).is_empty());

    let cd_eslint_ext = process_deps_json("cd-eslint-ext.mts");
    assert!(linked_paths(&cd_eslint_ext).is_empty());
    assert!(unreadable_diagnostics(&cd_eslint_ext).is_empty());

    let cd_exec_start = process_deps_json("cd-exec-start.mts");
    assert!(linked_paths(&cd_exec_start).is_empty());
    assert_eq!(unreadable_diagnostics(&cd_exec_start).len(), 4);

    let cd_subshell = process_deps_json("cd-subshell-server.mts");
    assert!(linked_paths(&cd_subshell).is_empty());
    assert_eq!(unreadable_diagnostics(&cd_subshell).len(), 3);

    let cd_subshell_only = process_deps_json("cd-subshell-only.mts");
    assert!(linked_paths(&cd_subshell_only).is_empty());
    assert_eq!(unreadable_diagnostics(&cd_subshell_only).len(), 1);

    let subshell_no_cd = process_deps_json("subshell-no-cd.mts");
    assert_eq!(linked_paths(&subshell_no_cd), vec!["server.mjs"]);
    assert!(unreadable_diagnostics(&subshell_no_cd).is_empty());

    let cd_prefix_chain = process_deps_json("cd-prefix-chain.mts");
    assert!(linked_paths(&cd_prefix_chain).is_empty());
    let chain_diags = unreadable_diagnostics(&cd_prefix_chain);
    assert_eq!(chain_diags.len(), 7);
    let details: Vec<&str> = chain_diags
        .iter()
        .filter_map(|d| d["detail"].as_str())
        .collect();
    assert!(details.iter().any(|d| d.contains("`./setup`, `a.mjs`")));
    assert!(details.iter().any(|d| d.contains("`./prepare`, `b.mjs`")));
    assert!(details.iter().any(|d| d.contains("`./daemon`, `h.mjs`")));
    assert!(details
        .iter()
        .any(|d| d.contains("`./node_modules/.bin/dotenvx`, `server.mjs`")));
    assert!(!details.iter().any(|d| d.contains("/usr/bin/docker")));

    let cd_after_rparen = process_deps_json("cd-after-rparen-string.mts");
    assert!(linked_paths(&cd_after_rparen).is_empty());
    assert_eq!(unreadable_diagnostics(&cd_after_rparen).len(), 1);

    let unlisted_no_dashdash = process_deps_json("wrapped-unlisted-no-dashdash.mts");
    assert_eq!(linked_paths(&unlisted_no_dashdash), vec!["app/server.mjs"]);
    assert!(unreadable_diagnostics(&unlisted_no_dashdash).is_empty());

    let quoted_env = process_deps_json("wrapped-quoted-env-space.mts");
    assert_eq!(linked_paths(&quoted_env), vec!["app/server.mjs"]);
    assert!(unreadable_diagnostics(&quoted_env).is_empty());
}

#[test]
fn vitest_plan_selects_tests_launching_after_cd_and_prefix_path() {
    let root = fixture_root().join("vitest-plan");
    for (changed, expected_test) in [("app/a.mjs", "a.test.ts"), ("app/b.mjs", "b.test.ts")] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "tests",
                "plan",
                "vitest",
                "--root",
                root.to_str().unwrap(),
                "--changed-file",
                changed,
                "--format",
                "json",
            ])
            .output()
            .expect("run vitest plan");
        assert!(
            output.status.success(),
            "vitest plan {changed} failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        let json: Value = serde_json::from_slice(&output.stdout).expect("parse plan json");
        let selected: Vec<&str> = json["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["test_file"].as_str())
            .collect();
        assert_eq!(selected, vec![expected_test], "{changed}");
    }
}

#[test]
fn interpolated_wrapper_values_and_quoted_runners_keep_root_script() {
    for file in [
        "wrapped-timeout-template.mts",
        "wrapped-nice-template.mts",
        "wrapped-concurrently-quoted.mts",
        "wrapped-bun-target-node.mts",
    ] {
        let deps = process_deps_json(file);
        assert_eq!(linked_paths(&deps), vec!["server.mjs"], "{file}");
        assert!(unreadable_diagnostics(&deps).is_empty(), "{file}");
    }
}
