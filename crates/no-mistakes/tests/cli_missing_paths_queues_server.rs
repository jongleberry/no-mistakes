//! Missing-path behavior for `queues` and `server` CLI subcommands.
//! See `test-cases/queues-server-missing-paths/fixture`.

use crate::saved_fixture::materialize_path;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queues-server-missing-paths/fixture")
}

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

fn repository() -> TempDir {
    let fixture = materialize_path(&fixture_dir());
    let root = fixture.path();
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "base"]);
    git(root, &["rm", "-q", "src/staged.ts"]);
    fixture
}

fn run(directory: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap()
}

fn json_ok(directory: &Path, args: &[&str]) -> Value {
    let output = run(directory, args);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn error(directory: &Path, args: &[&str]) -> String {
    let output = run(directory, args);
    assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
    assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    stderr
        .lines()
        .find(|line| line.starts_with("error: "))
        .unwrap_or_else(|| panic!("{args:?}: {stderr}"))
        .to_string()
}

#[test]
fn queue_topic_selectors_survive_unmatched_and_filtered_sites() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queues-server-missing-paths/topics");
    let check = run(&root, &["queues", "check", "--format", "json"]);
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    let findings: Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(findings[0]["kind"], "unmatched-producer");
    assert_eq!(findings[0]["queueFile"], "default");
    assert_eq!(findings[0]["job"], "orders");

    for command in ["edges", "related"] {
        let query = |topic: &str, filters: &[&str]| {
            let mut args = vec!["queues", command, topic, "--format", "json"];
            args.extend_from_slice(filters);
            json_ok(&root, &args)
        };
        assert_eq!(query("default#orders", &[]), json!([]));
        let named = "billing#billing:invoices";
        assert!(!query(named, &[]).as_array().unwrap().is_empty());
        assert_eq!(query(named, &["--filter", "orders/**"]), json!([]));
        for (missing, path) in [("billing", "billing"), ("typo#orders", "typo")] {
            let message = error(&root, &["queues", command, missing, "--format", "json"]);
            assert_eq!(message, format!("error: not a file: {path}"));
        }
    }
}

#[test]
fn queues_and_server_reject_mistyped_paths_in_git_repo() {
    let fixture = repository();
    let root = fixture.path();
    let abs_missing = root.join("src/does-not-exist.ts");
    let abs_missing = abs_missing.to_str().unwrap();

    for cmd in [
        &["queues", "edges"][..],
        &["queues", "related"],
        &["server", "routes"],
        &["server", "edges"],
        &["server", "related"],
    ] {
        for missing in [
            "src/does-not-exist.ts",
            "./src/does-not-exist.ts",
            abs_missing,
        ] {
            let mut args = cmd.to_vec();
            args.extend([missing, "--format", "json"]);
            assert_eq!(
                error(root, &args),
                format!("error: not a file: {missing}"),
                "{args:?}"
            );
        }
        let mut mixed = cmd.to_vec();
        mixed.extend([
            "src/unrelated.ts",
            "src/does-not-exist.ts",
            "--format",
            "json",
        ]);
        assert_eq!(
            error(root, &mixed),
            "error: not a file: src/does-not-exist.ts",
            "{mixed:?}"
        );
    }

    for cmd in [&["queues", "edges"][..], &["queues", "related"]] {
        let mut args = cmd.to_vec();
        args.extend(["src/does-not-exist.ts#sendDigest", "--format", "json"]);
        assert_eq!(
            error(root, &args),
            "error: not a file: src/does-not-exist.ts",
            "{args:?}"
        );
    }
}

#[test]
fn queues_and_server_accept_unmatched_deleted_nodes_and_routes() {
    let fixture = repository();
    let root = fixture.path();

    for cmd in [
        &["queues", "edges"][..],
        &["queues", "related"],
        &["server", "routes"],
        &["server", "edges"],
        &["server", "related"],
    ] {
        for file in ["src/unrelated.ts", "src/staged.ts"] {
            let mut args = cmd.to_vec();
            args.extend([file, "--format", "json"]);
            assert_eq!(json_ok(root, &args), json!([]), "{args:?}");
        }
    }

    for cmd in [&["queues", "edges"][..], &["queues", "related"]] {
        for target in [
            "src/enqueue.ts",
            "src/queues.ts#sendDigest",
            "./src/queues.ts#sendDigest",
        ] {
            let mut args = cmd.to_vec();
            args.extend([target, "--format", "json"]);
            assert!(
                !json_ok(root, &args).as_array().unwrap().is_empty(),
                "{args:?}"
            );
        }
        let mut unmatched = cmd.to_vec();
        unmatched.extend(["src/queues.ts#other", "--format", "json"]);
        assert_eq!(json_ok(root, &unmatched), json!([]), "{unmatched:?}");
    }

    for cmd in [
        &["server", "routes"][..],
        &["server", "edges"],
        &["server", "related"],
    ] {
        let mut by_file = cmd.to_vec();
        by_file.extend(["src/routes.ts", "--format", "json"]);
        assert!(
            !json_ok(root, &by_file).as_array().unwrap().is_empty(),
            "{by_file:?}"
        );
        let mut by_route = cmd.to_vec();
        by_route.extend(["/api/orders", "--format", "json"]);
        let route_out = json_ok(root, &by_route);
        if cmd == ["server", "edges"] {
            assert_eq!(route_out, json!([]), "{by_route:?}");
        } else {
            assert!(!route_out.as_array().unwrap().is_empty(), "{by_route:?}");
        }
        let mut unmatched = cmd.to_vec();
        unmatched.extend(["/api/does-not-exist", "--format", "json"]);
        assert_eq!(json_ok(root, &unmatched), json!([]), "{unmatched:?}");
    }
}

#[test]
fn queues_and_server_check_paths_outside_git_repo() {
    let fixture = materialize_path(&fixture_dir());
    let root = fixture.path();

    for cmd in [
        &["queues", "edges"][..],
        &["queues", "related"],
        &["server", "routes"],
        &["server", "edges"],
        &["server", "related"],
    ] {
        let mut missing = cmd.to_vec();
        missing.extend(["src/does-not-exist.ts", "--format", "json"]);
        assert_eq!(
            error(root, &missing),
            "error: not a file: src/does-not-exist.ts",
            "{missing:?}"
        );

        let mut unrelated = cmd.to_vec();
        unrelated.extend(["src/unrelated.ts", "--format", "json"]);
        assert_eq!(json_ok(root, &unrelated), json!([]), "{unrelated:?}");
    }
}
