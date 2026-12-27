//! A path, an export name or a `--root` that does not exist must not read as a
//! proven empty answer. See `test-cases/codebase-analysis/missing-paths`.

use crate::saved_fixture::materialize_path;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

const UNKNOWN: &str = "not on disk and not known to Git: deleted earlier or misspelled";

fn case() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/codebase-analysis/missing-paths")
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
    let fixture = materialize_path(&case().join("fixture"));
    let root = fixture.path();
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "base"]);
    git(root, &["rm", "-q", "src/staged.ts"]);
    std::fs::remove_file(root.join("src/unstaged.ts")).unwrap();
    std::fs::copy(case().join("untracked/src/new.ts"), root.join("src/new.ts")).unwrap();
    fixture
}

fn run(directory: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap()
}

fn report(directory: &Path, args: &[&str]) -> Value {
    let output = run(directory, args);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The error line, after checking that the command failed without an answer.
fn error(directory: &Path, args: &[&str]) -> String {
    let output = run(directory, args);
    assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
    assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    let line = stderr.lines().find(|line| line.starts_with("error: "));
    line.unwrap_or_else(|| panic!("{args:?}: {stderr}"))
        .to_string()
}

#[test]
fn a_query_rejects_a_path_that_never_existed() {
    let fixture = repository();
    let root = fixture.path();
    for command in [
        "dependents",
        "dependencies",
        "related",
        "flow",
        "import-usages",
        "importers",
    ] {
        for path in ["scr/b.ts", "src/bb.ts"] {
            assert_eq!(
                error(root, &[command, path]),
                format!("error: not a file: {path}"),
                "{command}"
            );
        }
    }
    // One typo among existing files would otherwise make the answer partial.
    assert_eq!(
        error(root, &["dependents", "src/b.ts", "src/bb.ts"]),
        "error: not a file: src/bb.ts"
    );
    for path in [
        "scripts/deplyo.sh",
        "src/icno.svg",
        "scr/App.vue",
        "Acme.Web/Scv.cs",
    ] {
        assert_eq!(
            error(root, &["dependents", path]),
            format!("error: not a file: {path}"),
            "{path}"
        );
    }
    report(root, &["dependents", "Acme.Web/Svc.cs", "--json"]);
}

#[test]
fn a_query_accepts_new_and_deleted_files() {
    let fixture = repository();
    let root = fixture.path();
    for command in ["dependents", "dependencies", "flow", "import-usages"] {
        for path in ["src/new.ts", "src/staged.ts", "src/unstaged.ts"] {
            report(root, &[command, path, "--json"]);
        }
    }
    // The working directory is the second place a path can start from.
    let cwd = root.join("src");
    for file in ["staged.ts", "../src/staged.ts"] {
        let nested = report(&cwd, &["dependents", file, "--root", "..", "--json"]);
        assert_eq!(nested["files"], json!([]));
    }
}

#[test]
fn a_query_accepts_package_names_that_look_like_files() {
    let fixture = repository();
    let root = fixture.path();
    let dependents = |name| report(root, &["dependents", name, "--json"])["files"].clone();

    assert_eq!(dependents("chart.js")[0]["path"], "package.json");
    // Not declared, but imported.
    assert_eq!(dependents("charts/line.js")[0]["path"], "src/a.ts");
    assert_eq!(dependents("bullmq"), json!([]));
    assert_eq!(dependents("github.com/nats-io/nats.go"), json!([]));
    assert_eq!(dependents("gopkg.in/yaml.v3"), json!([]));
    let forward = report(root, &["dependencies", "charts/line.js", "--json"]);
    assert_eq!(forward["files"], json!([]));
}

#[test]
fn removed_exports_with_importers_and_commonjs_root_exports_are_accepted() {
    let fixture = repository();
    let root = fixture.path();
    let props = report(root, &["dependents", "src/b.ts#Props", "--json"]);
    assert!(props["files"]
        .as_array()
        .is_some_and(|files| files.iter().any(|f| f["path"] == "src/removed_type.ts")));
    let old = report(root, &["dependents", "src/b.ts#old", "--json"]);
    assert!(old["files"]
        .as_array()
        .is_some_and(|files| files.iter().any(|f| f["path"] == "src/removed_helper.ts")));
    for target in ["src/auth.cjs#reset", "src/client.cjs#create"] {
        let out = report(root, &["dependents", target, "--json"]);
        assert_eq!(out["files"], json!([]));
    }
    assert_eq!(
        error(root, &["dependents", "src/extra.cjs#nope"]),
        "error: src/extra.cjs exports no `nope`"
    );
}

#[test]
fn a_list_with_an_earlier_deletion_answers_for_the_rest_and_warns() {
    let fixture = repository();
    let root = fixture.path();
    git(root, &["rm", "-q", "src/deleted_earlier.ts"]);
    git(
        root,
        &[
            "commit",
            "-q",
            "-m",
            "delete earlier",
            "--",
            "src/deleted_earlier.ts",
        ],
    );
    let expected = "not on disk; deleted in an earlier commit";
    for command in ["dependents", "dependencies", "related"] {
        let output = run(
            root,
            &[command, "src/b.ts", "src/deleted_earlier.ts", "--json"],
        );
        assert_eq!(output.status.code(), Some(0), "{command}: {output:?}");
        let body: Value = serde_json::from_slice(&output.stdout).unwrap();
        if command != "dependencies" {
            assert!(body["files"]
                .as_array()
                .is_some_and(|files| files.iter().any(|f| f["path"] == "src/a.ts")));
        }
        assert!(body["diagnostics"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                item["kind"] == "deleted-entrypoint"
                    && item["file"] == "src/deleted_earlier.ts"
                    && item["detail"] == expected
            })
        }));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains(&format!("warning: src/deleted_earlier.ts: {expected}")),
            "{command}: {stderr}"
        );
        assert_eq!(
            error(
                root,
                &[command, "src/b.ts", "src/deleted_earlier.ts", "scr/b.ts"]
            ),
            "error: not a file: scr/b.ts",
            "{command}"
        );
    }
    let output = run(
        root,
        &[
            "import-usages",
            "src/a.ts",
            "src/deleted_earlier.ts",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let body: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(body["files"]
        .as_array()
        .is_some_and(|files| files.iter().any(|f| f["path"] == "src/a.ts")));
    assert_eq!(
        body["warnings"],
        json!([{ "path": "src/deleted_earlier.ts", "message": expected }])
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(&format!("warning: src/deleted_earlier.ts: {expected}")),
        "{stderr}"
    );
    assert_eq!(
        error(
            root,
            &[
                "import-usages",
                "src/a.ts",
                "src/deleted_earlier.ts",
                "scr/b.ts"
            ]
        ),
        "error: not a file: scr/b.ts"
    );
}

#[test]
fn a_shallow_or_unreadable_repo_warns_neutrally_and_answers_for_the_rest() {
    let fixture = repository();
    let root = fixture.path();
    git(root, &["rm", "-q", "src/deleted_earlier.ts"]);
    git(
        root,
        &[
            "commit",
            "-q",
            "-m",
            "delete earlier",
            "--",
            "src/deleted_earlier.ts",
        ],
    );
    let shallow_dir = TempDir::new().unwrap();
    let shallow = shallow_dir.path().join("repo");
    let status = Command::new("git")
        .args(["clone", "-q", "--depth=1", "--no-local"])
        .arg(root)
        .arg(&shallow)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .unwrap();
    assert!(status.success());

    for command in ["dependents", "dependencies", "related"] {
        let output = run(
            &shallow,
            &[command, "src/b.ts", "src/deleted_earlier.ts", "--json"],
        );
        assert_eq!(output.status.code(), Some(0), "{command}: {output:?}");
        let body: Value = serde_json::from_slice(&output.stdout).unwrap();
        if command != "dependencies" {
            assert!(body["files"]
                .as_array()
                .is_some_and(|files| files.iter().any(|f| f["path"] == "src/a.ts")));
        }
        assert!(body["diagnostics"].as_array().is_some_and(|items| {
            items.iter().any(|item| {
                item["kind"] == "deleted-entrypoint"
                    && item["file"] == "src/deleted_earlier.ts"
                    && item["detail"] == UNKNOWN
            })
        }));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains(&format!("warning: src/deleted_earlier.ts: {UNKNOWN}")),
            "{command}: {stderr}"
        );
    }
    let pkg = report(&shallow, &["dependents", "charts/line.js", "--json"]);
    assert_eq!(pkg["files"][0]["path"], "src/a.ts");
    assert_eq!(pkg["diagnostics"], json!([]));

    let usages = run(
        &shallow,
        &[
            "import-usages",
            "src/a.ts",
            "src/deleted_earlier.ts",
            "--json",
        ],
    );
    assert_eq!(usages.status.code(), Some(0), "{usages:?}");
    let body: Value = serde_json::from_slice(&usages.stdout).unwrap();
    assert_eq!(
        body["warnings"],
        json!([{ "path": "src/deleted_earlier.ts", "message": UNKNOWN }])
    );
    assert!(String::from_utf8(usages.stderr)
        .unwrap()
        .contains(&format!("warning: src/deleted_earlier.ts: {UNKNOWN}")));

    for target in ["src/deleted_earlier.ts", "src/staged.ts"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(root)
            .env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", root.join(".no-gitconfig"))
            .env_remove("GIT_CONFIG_PARAMETERS")
            .env_remove("GIT_CONFIG_COUNT")
            .args(["dependents", "src/b.ts", target, "--json"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{target}: {output:?}");
        let body: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(body["files"]
            .as_array()
            .is_some_and(|files| files.iter().any(|f| f["path"] == "src/a.ts")));
        assert!(
            body["diagnostics"].as_array().is_some_and(|items| {
                items.iter().any(|item| {
                    item["kind"] == "deleted-entrypoint"
                        && item["file"] == target
                        && item["detail"] == UNKNOWN
                })
            }),
            "{target}: {body}"
        );
        assert!(String::from_utf8(output.stderr)
            .unwrap()
            .contains(&format!("warning: {target}: {UNKNOWN}")));
    }
}

#[test]
fn a_query_rejects_an_export_that_the_file_does_not_have() {
    let fixture = repository();
    let root = fixture.path();
    for command in ["dependents", "flow"] {
        for name in ["nope", "hidden", "default"] {
            assert_eq!(
                error(root, &[command, &format!("src/b.ts#{name}")]),
                format!("error: src/b.ts exports no `{name}`"),
                "{command}"
            );
        }
        // The last three can exist: `export *`, a computed CommonJS export, and
        // the default import of a CommonJS module.
        for target in [
            "src/b.ts#b",
            "src/star.ts#b",
            "src/partial.cjs#later",
            "src/extra.cjs#default",
        ] {
            report(root, &[command, target, "--json"]);
        }
    }
    // A call can start at a function that is not exported.
    let private = ["src/b.ts#hidden", "--relationship", "call", "--json"];
    report(root, &[&["dependents"], &private[..]].concat());
}

#[test]
fn a_changed_file_that_never_existed_is_a_warning() {
    let fixture = repository();
    let root = fixture.path();
    let known = ["src/b.ts", "src/new.ts", "src/staged.ts", "src/unstaged.ts"];
    let unknown = json!([{
        "type": "unknown-changed-file",
        "message": UNKNOWN,
        "file": "scr/b.ts",
    }]);

    let ci = |files: &[&str]| {
        let args = [&["ci", "impact", "--json"], files].concat();
        report(root, &args)["warnings"].clone()
    };
    assert_eq!(ci(&known), json!([]));
    assert_eq!(
        ci(&["src/b.ts", "scr/b.ts", "scr/b.ts"]),
        json!([{ "path": "scr/b.ts", "message": UNKNOWN }])
    );

    let checks = |files: &[&str]| {
        let args = [&["impacted-checks", "--json"], files].concat();
        report(root, &args)["warnings"].clone()
    };
    assert_eq!(checks(&known), json!([]));
    assert_eq!(checks(&["src/b.ts", "scr/b.ts"]), unknown);

    let plan = |files: &[&str]| {
        let mut args = vec!["tests", "plan", "vitest", "--json"];
        args.extend(files.iter().flat_map(|file| ["--changed-file", *file]));
        report(root, &args)["warnings"].clone()
    };
    assert_eq!(plan(&known), json!([]));
    assert_eq!(plan(&["src/b.ts", "scr/b.ts"]), unknown);
}

#[test]
fn the_paths_format_prints_the_warning_to_stderr() {
    let fixture = repository();
    for command in [
        &["ci", "impact", "scr/b.ts"][..],
        &["impacted-checks", "scr/b.ts"],
        &["tests", "plan", "vitest", "--changed-file", "scr/b.ts"],
    ] {
        let output = run(fixture.path(), &[command, &["--format", "paths"]].concat());
        assert_eq!(output.status.code(), Some(0), "{command:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{command:?}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        let expected = format!("warning: scr/b.ts: {UNKNOWN}");
        assert!(stderr.lines().any(|line| line == expected), "{stderr}");
    }
}

#[test]
fn only_the_disk_answers_outside_a_git_repository() {
    let fixture = materialize_path(&case().join("fixture"));
    let root = fixture.path();
    std::fs::remove_file(root.join("src/staged.ts")).unwrap();

    report(root, &["dependents", "src/b.ts", "--json"]);
    assert_eq!(
        error(root, &["dependents", "src/bb.ts"]),
        "error: not a file: src/bb.ts"
    );
    let changed = report(root, &["ci", "impact", "src/staged.ts", "--json"]);
    assert_eq!(changed["warnings"][0]["path"], "src/staged.ts");
}

#[test]
fn every_command_rejects_a_root_that_is_not_a_directory() {
    let fixture = materialize_path(&case().join("fixture"));
    for command in [
        &["dependents", "src/b.ts"][..],
        &["check"],
        &["ci", "impact", "src/b.ts"],
        &["queues", "check"],
        &["server", "routes"],
        &["tests", "plan", "vitest", "--changed-file", "src/b.ts"],
    ] {
        for (root, reason) in [
            ("no-such-dir", "root directory does not exist"),
            ("package.json", "root is not a directory"),
        ] {
            assert_eq!(
                error(fixture.path(), &[command, &["--root", root]].concat()),
                format!("error: invalid --root: {reason}: {root}"),
                "{command:?}"
            );
        }
    }
}

#[test]
fn shared_queue_job_names_and_qualified_names_are_accepted() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/queue-worker-processors/shared-job-both-queues");
    let shared = report(&root, &["dependents", "queues.ts#cleanup", "--json"]);
    assert!(shared["files"]
        .as_array()
        .is_some_and(|files| !files.is_empty()));
    let qualified = report(&root, &["dependents", "queues.ts#emails:cleanup", "--json"]);
    assert!(qualified["files"]
        .as_array()
        .is_some_and(|files| !files.is_empty()));
    assert_eq!(
        error(&root, &["dependents", "queues.ts#no-such-job"]),
        "error: queues.ts exports no `no-such-job`"
    );
}

#[path = "cli_missing_paths/rest_and_alias.rs"]
mod rest_and_alias;
