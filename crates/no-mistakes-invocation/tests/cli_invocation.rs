use std::ffi::OsString;
#[cfg(unix)]
use std::io::Read;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Stdio;
use std::process::{Command, Output};
#[cfg(unix)]
use std::time::{Duration, Instant};
#[cfg(unix)]
use wait_timeout::ChildExt;

#[cfg(unix)]
#[path = "cli_invocation/fsmonitor.rs"]
mod fsmonitor;

#[cfg(unix)]
#[test]
fn hung_fsmonitor_times_out_and_releases_the_invocation_lock() {
    fsmonitor::run();
}

fn selected_cli(
    cargo_bin: Option<&str>,
    workspace: bool,
    private_smoke_cli: Option<OsString>,
    cli_override: Option<OsString>,
) -> Option<PathBuf> {
    cargo_bin
        .filter(|_| workspace)
        .map(PathBuf::from)
        .or_else(|| private_smoke_cli.map(PathBuf::from))
        .or_else(|| cli_override.map(PathBuf::from))
        .or_else(|| cargo_bin.map(PathBuf::from))
}

#[test]
fn smoke_cli_selection_uses_the_expected_build() {
    let private = || Some(OsString::from("private-cli"));
    let inherited = || Some(OsString::from("stale-cli"));
    assert_eq!(
        selected_cli(Some("workspace-cli"), true, private(), inherited()),
        Some(PathBuf::from("workspace-cli"))
    );
    assert_eq!(
        selected_cli(None, true, private(), inherited()),
        Some(PathBuf::from("private-cli"))
    );
    assert_eq!(
        selected_cli(Some("workspace-cli"), false, None, inherited()),
        Some(PathBuf::from("stale-cli"))
    );
}

fn bin() -> PathBuf {
    if let Some(path) = selected_cli(
        option_env!("CARGO_BIN_EXE_no-mistakes"),
        std::env::var("NO_MISTAKES_WORKSPACE_VALIDATION").as_deref() == Ok("1"),
        std::env::var_os("NO_MISTAKES_LOCAL_SMOKE_CLI_BIN"),
        std::env::var_os("NO_MISTAKES_CLI_BIN"),
    ) {
        return path;
    }
    if let Some(path) = std::env::var_os("CARGO_BIN_EXE_no-mistakes") {
        return PathBuf::from(path);
    }
    let name = format!("no-mistakes{}", std::env::consts::EXE_SUFFIX);
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(5) {
            let candidate = ancestor.join(&name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    panic!("NO_MISTAKES_CLI_BIN must point to the built no-mistakes binary");
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr should be utf8")
}

#[cfg(unix)]
#[test]
fn lockfile_git_discovery_timeout_does_not_render_partial_output() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/invocation/git-discovery-timeout");
    let fake_bin = fixture.join("bin");
    let root = fixture.join("repo");
    let home = tempfile::tempdir().unwrap();
    let path = std::env::join_paths(std::iter::once(fake_bin).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .unwrap();

    let output = Command::new(bin())
        .args([
            "--timeout",
            "1",
            "lockfile",
            "diff",
            "--root",
            root.to_str().unwrap(),
            "--base",
            "HEAD",
        ])
        .env("PATH", path)
        .env("HOME", home.path())
        .env("XDG_CACHE_HOME", home.path())
        .output()
        .expect("no-mistakes should run");

    assert_eq!(output.status.code(), Some(124));
    // The default lockfile format is JSON. Parse the whole stdout so a duplicate
    // watchdog/boundary error or any partial command payload fails this test.
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
            panic!(
                "one timeout document expected: {error}: {}",
                stdout(&output)
            )
        });
    assert_eq!(report.as_object().unwrap().len(), 1);
    assert_eq!(report["error"]["kind"], "deadline");
    assert_eq!(report["error"]["exitCode"], 124);
    assert!(report["error"]["phase"].is_null() || report["error"]["phase"] == "command");
    // The watcher reports "timed out". The child-wait path reports "deadline
    // elapsed" and can win the race. Either diagnostic is the timeout.
    let error = stderr(&output);
    assert!(
        error.contains("timed out") || error.contains("deadline elapsed"),
        "timeout must name itself on stderr: {error}"
    );
}

#[test]
fn invocation_help_documents_independent_timeouts_and_lock_failure() {
    let output = run(&["--help"]);

    assert!(output.status.success());
    let help = stdout(&output);
    assert!(help.contains("--timeout <SECONDS>"));
    assert!(help.contains("--invocation-timeout-ms <MILLISECONDS>"));
    assert!(help.contains("--lock-timeout <SECONDS>"));
    assert!(help.contains("--fail-on-lock"));
    assert!(help.contains("--profile"));
    assert!(help.contains("[default: 30]"));
}

#[test]
fn invocation_options_are_global_at_root_command_and_leaf_boundaries() {
    for args in [
        vec![
            "--timeout",
            "0",
            "--lock-timeout",
            "0",
            "--fail-on-lock",
            "dependencies",
            "--help",
        ],
        vec![
            "dependencies",
            "--timeout",
            "0",
            "--lock-timeout",
            "0",
            "--fail-on-lock",
            "--help",
        ],
        vec![
            "tests",
            "plan",
            "--timeout",
            "0",
            "--lock-timeout",
            "0",
            "--fail-on-lock",
            "--help",
        ],
    ] {
        let output = run(&args);
        assert!(
            output.status.success(),
            "{} failed: {}",
            args.join(" "),
            stderr(&output)
        );
    }
}

#[test]
fn ordinary_check_still_finishes_inside_its_timeout() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let output = Command::new(bin())
        .args([
            "--timeout",
            "30",
            "--lock-timeout",
            "5",
            "check",
            "--root",
            root.to_str().expect("utf8 root"),
        ])
        .output()
        .expect("check empty fixture");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn invocation_timeouts_reject_non_integer_cli_values() {
    for option in ["--timeout", "--lock-timeout", "--invocation-timeout-ms"] {
        let output = run(&["dependencies", option, "1.5", "--help"]);

        assert_eq!(output.status.code(), Some(2));
        let error = stderr(&output);
        assert!(error.contains("invalid value '1.5'"), "{error}");
        assert!(error.contains(option), "{error}");
    }
}

#[test]
fn invocation_milliseconds_reject_zero_without_starting_a_command() {
    let output = run(&["--invocation-timeout-ms", "0", "check"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--invocation-timeout-ms"));
}

#[test]
fn ordinary_check_accepts_the_shared_millisecond_budget() {
    let output = budgeted_check_command()
        .output()
        .expect("check empty fixture with an invocation budget");
    assert!(output.status.success(), "{}", stderr(&output));
}

pub(super) fn budgeted_check_command() -> Command {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let executable = bin();
    let mut command = Command::new(&executable);
    command
        // Archived test binaries can run without Cargo's per-process lock marker.
        .env("CARGO_BIN_EXE_no-mistakes", &executable)
        .args(["--invocation-timeout-ms", "3500", "check", "--root"])
        .arg(root);
    command
}

#[cfg(unix)]
#[test]
fn millisecond_invocation_budget_stops_blocked_config_loading() {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join("blocked.yml");
    assert!(Command::new("mkfifo")
        .arg(&config)
        .status()
        .unwrap()
        .success());
    let mut child = Command::new(bin())
        .env("NO_MISTAKES_LOCK_DIR", root.path())
        .args([
            "--invocation-timeout-ms",
            "2500",
            "--timeout",
            "5",
            "check",
            "--root",
            root.path().to_str().unwrap(),
            "--config",
            config.to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let status = child
        .wait_timeout(Duration::from_secs(8))
        .unwrap()
        .unwrap_or_else(|| {
            let _ = child.kill();
            let _ = child.wait();
            panic!("forced backstop: shared native budget did not stop config loading");
        });
    let output = child.wait_with_output().unwrap();
    assert_eq!(status.code(), Some(124));
    assert!(output.stdout.is_empty());
    assert!(
        stderr(&output).contains("2500 milliseconds"),
        "{}",
        stderr(&output)
    );
}

#[cfg(unix)]
fn msbuild_report(mode: &str) -> (i32, serde_json::Value) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = root.join("test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget");
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("launches");
    let output = Command::new(bin())
        .env("MSBUILD_TEST_LOG", &log)
        .env("MSBUILD_TEST_MODE", mode)
        .env("PATH", root.join("fixtures/invocation/msbuild-stall"))
        .env("CARGO_BIN_EXE_no-mistakes", bin())
        .args(["check", "--root"])
        .arg(project)
        .args(["--timeout", "4", "--jobs", "1", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(std::fs::read_to_string(log).unwrap(), "msbuild\n");
    let report = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", stderr(&output)));
    (output.status.code().unwrap(), report)
}

#[cfg(unix)]
#[test]
fn exited_msbuild_keeps_evaluated_items_despite_inherited_output() {
    let (code, report) = msbuild_report("exited");
    assert_eq!(code, 0);
    assert_eq!(report["rules"], serde_json::json!([]));
    assert_eq!(report["warnings"], serde_json::json!([]));
    assert!(report.get("incomplete").is_none());
}

#[cfg(unix)]
#[test]
fn stalled_msbuild_deadline_names_the_running_project() {
    let (code, report) = msbuild_report("running");
    assert_eq!(code, 124);
    assert_eq!(report.as_object().unwrap().len(), 1);
    assert_eq!(report["error"]["kind"], "deadline");
    assert_eq!(report["error"]["exitCode"], 124);
    let message = report["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("dotnet msbuild src/App/App.csproj"),
        "{message}"
    );
}

#[cfg(unix)]
#[test]
fn msbuild_launches_once_per_project_across_queues_tests_http_and_exports() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project =
        root.join("test-cases/rules/production-exports-only-used-by-tests/fixture/native/csharp");
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("launches");
    let output = Command::new(bin())
        .env("MSBUILD_TEST_LOG", &log)
        .env("MSBUILD_TEST_MODE", "projects")
        .env("PATH", root.join("fixtures/invocation/msbuild-stall"))
        .env("CARGO_BIN_EXE_no-mistakes", bin())
        .args(["check", "--root"])
        .arg(&project)
        .arg("--config")
        .arg(project.join("shared-check.yml"))
        .args(["--jobs", "1", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["queues"][0]["kind"], "unmatched-producer");
    assert_eq!(
        report["rules"][0]["rule"],
        "production-exports-only-used-by-tests"
    );

    // Count process starts directly. A call outside the store also bypasses
    // the store's evaluation counter.
    let launches = std::fs::read_to_string(log).unwrap();
    let mut projects: Vec<_> = launches.lines().collect();
    projects.sort_unstable();
    assert_eq!(projects, ["AppLib.Tests.csproj", "AppLib.csproj"]);
}
