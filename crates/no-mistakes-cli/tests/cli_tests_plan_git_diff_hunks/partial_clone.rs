const PARTIAL_CLONE_NOTE: &str =
    "note: partial Git clone; Git may download missing objects from the remote";

fn partial_clone_origin(dir: &std::path::Path) -> String {
    setup_git_repo(dir);
    let base = stdout(&git(&["rev-parse", "HEAD"], dir)).trim().to_string();
    std::fs::copy(
        fixture_dir("basic/after-helper.mts"),
        dir.join("helper.mts"),
    )
    .unwrap();
    git_commit_all(dir, "change");
    let allow = git(&["config", "uploadpack.allowFilter", "true"], dir);
    assert!(allow.status.success(), "{allow:?}");
    base
}

fn clone_local_file(origin: &std::path::Path, filter: Option<&str>) -> tempfile::TempDir {
    let target = tempfile::tempdir().unwrap();
    let url = format!("file://{}", origin.display());
    let mut args = vec!["clone", "--quiet"];
    if let Some(filter) = filter {
        args.push("--filter");
        args.push(filter);
    }
    args.push(&url);
    args.push(target.path().to_str().unwrap());
    let clone = Command::new("git").args(&args).output().unwrap();
    assert!(clone.status.success(), "{clone:?}");
    target
}

fn count_partial_clone_notes(stderr: &str) -> usize {
    stderr
        .lines()
        .filter(|line| line.trim() == PARTIAL_CLONE_NOTE)
        .count()
}

fn assert_no_partial_clone_note(stderr: &str) {
    assert!(
        !stderr.contains("partial Git clone"),
        "unexpected partial clone note in stderr: {stderr}"
    );
}

fn trace_has_git_config_probe(trace: &str) -> bool {
    trace.lines().any(|line| {
        serde_json::from_str::<serde_json::Value>(line)
            .ok()
            .is_some_and(|event| event["event"] == "cmd_name" && event["name"] == "config")
    })
}

#[test]
fn partial_clone_base_queries_note_on_stderr_without_json_warnings() {
    let origin_dir = crate::saved_fixture::materialize_path(&fixture_dir("basic/initial"));
    let base = partial_clone_origin(origin_dir.path());
    let full = clone_local_file(origin_dir.path(), None);
    let refspec = format!("{base}...HEAD");

    let cases: [(&str, Vec<&str>); 3] = [
        (
            "tests-plan-base",
            vec!["tests", "plan", "vitest", "--base", &base, "--json"],
        ),
        (
            "tests-plan-from-git-diff",
            vec![
                "tests",
                "plan",
                "vitest",
                "--from-git-diff",
                &refspec,
                "--json",
            ],
        ),
        (
            "impacted-checks-base",
            vec!["impacted-checks", "--base", &base, "--json"],
        ),
    ];

    for (label, args) in &cases {
        let full_output = Command::new(bin())
            .args(args)
            .arg("--root")
            .arg(full.path())
            .output()
            .unwrap();
        let full_json = plan_json(&full_output);
        let full_stderr = String::from_utf8_lossy(&full_output.stderr);
        assert_no_partial_clone_note(&full_stderr);

        for filter in ["blob:none", "tree:0"] {
            let partial = clone_local_file(origin_dir.path(), Some(filter));
            let partial_output = Command::new(bin())
                .args(args)
                .arg("--root")
                .arg(partial.path())
                .output()
                .unwrap();
            let partial_json = plan_json(&partial_output);
            let partial_stderr = String::from_utf8_lossy(&partial_output.stderr);
            assert_eq!(partial_json, full_json, "{label} ({filter})");
            assert_eq!(
                partial_json["warnings"],
                serde_json::json!([]),
                "{label} ({filter})"
            );
            assert_eq!(
                count_partial_clone_notes(&partial_stderr),
                1,
                "{label} ({filter}) stderr: {partial_stderr}"
            );
        }
    }
}

#[test]
fn ordinary_queries_in_partial_clone_skip_partial_clone_probe() {
    let origin_dir = crate::saved_fixture::materialize_path(&fixture_dir("basic/initial"));
    let base = partial_clone_origin(origin_dir.path());
    let partial = clone_local_file(origin_dir.path(), Some("blob:none"));
    let trace_dir = tempfile::tempdir().unwrap();

    for (index, args) in [
        vec![
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "helper.mts",
            "--json",
        ],
        vec!["impacted-checks", "helper.mts", "--json"],
    ]
    .iter()
    .enumerate()
    {
        let trace_file = trace_dir.path().join(format!("events-{index}.jsonl"));
        let output = Command::new(bin())
            .args(args)
            .arg("--root")
            .arg(partial.path())
            .env("GIT_TRACE2_EVENT", &trace_file)
            .output()
            .unwrap();
        let _json = plan_json(&output);
        let trace = std::fs::read_to_string(&trace_file)
            .unwrap_or_else(|error| panic!("expected trace file for {args:?}: {error}"));
        assert!(
            !trace.trim().is_empty(),
            "expected non-empty Git trace for {args:?}"
        );
        assert!(
            !trace_has_git_config_probe(&trace),
            "unexpected git config probe in trace for {args:?}: {trace}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_no_partial_clone_note(&stderr);
    }

    let control_trace_file = trace_dir.path().join("events-base-control.jsonl");
    let control_output = Command::new(bin())
        .args(["tests", "plan", "vitest", "--base", &base, "--json"])
        .arg("--root")
        .arg(partial.path())
        .env("GIT_TRACE2_EVENT", &control_trace_file)
        .output()
        .unwrap();
    let _json = plan_json(&control_output);
    let control_stderr = String::from_utf8_lossy(&control_output.stderr);
    assert_eq!(
        count_partial_clone_notes(&control_stderr),
        1,
        "stderr: {control_stderr}"
    );
    let control_trace = std::fs::read_to_string(&control_trace_file)
        .expect("expected trace file for --base control");
    assert!(
        !control_trace.trim().is_empty(),
        "expected non-empty Git trace for --base control"
    );
    assert!(
        trace_has_git_config_probe(&control_trace),
        "expected git config probe in --base control trace: {control_trace}"
    );
}

#[test]
fn partial_clone_lockfile_diff_and_check_base_match_plan_notice() {
    let lock_fixtures =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lockfile");
    let lock_origin = tempfile::tempdir().unwrap();
    std::fs::copy(
        lock_fixtures.join("napi-lockfile-diff/lodash-4.17.20-old.yaml"),
        lock_origin.path().join("pnpm-lock.yaml"),
    )
    .unwrap();
    setup_git_repo(lock_origin.path());
    let lock_base = stdout(&git(&["rev-parse", "HEAD"], lock_origin.path()))
        .trim()
        .to_string();
    std::fs::copy(
        lock_fixtures.join("napi-lockfile-diff/lodash-4.17.21-new.yaml"),
        lock_origin.path().join("pnpm-lock.yaml"),
    )
    .unwrap();
    git_commit_all(lock_origin.path(), "bump");
    assert!(git(
        &["config", "uploadpack.allowFilter", "true"],
        lock_origin.path()
    )
    .status
    .success());

    let lock_full = clone_local_file(lock_origin.path(), None);
    let lock_partial = clone_local_file(lock_origin.path(), Some("blob:none"));
    let lock_full_out = Command::new(bin())
        .args(["lockfile", "diff", "--root"])
        .arg(lock_full.path())
        .args(["--base", &lock_base, "--format", "json"])
        .output()
        .unwrap();
    let lock_partial_out = Command::new(bin())
        .args(["lockfile", "diff", "--root"])
        .arg(lock_partial.path())
        .args(["--base", &lock_base, "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(plan_json(&lock_partial_out), plan_json(&lock_full_out));
    assert_no_partial_clone_note(&String::from_utf8_lossy(&lock_full_out.stderr));
    assert_eq!(
        count_partial_clone_notes(&String::from_utf8_lossy(&lock_partial_out.stderr)),
        1
    );

    let shrink_fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink");
    let check_origin = tempfile::tempdir().unwrap();
    std::fs::copy(
        shrink_fixtures.join("base-raised.yml"),
        check_origin.path().join(".no-mistakes.yml"),
    )
    .unwrap();
    setup_git_repo(check_origin.path());
    let check_base = stdout(&git(&["rev-parse", "HEAD"], check_origin.path()))
        .trim()
        .to_string();
    std::fs::copy(
        shrink_fixtures.join("head-raised.yml"),
        check_origin.path().join(".no-mistakes.yml"),
    )
    .unwrap();
    git_commit_all(check_origin.path(), "raise");
    assert!(git(
        &["config", "uploadpack.allowFilter", "true"],
        check_origin.path()
    )
    .status
    .success());

    let check_full = clone_local_file(check_origin.path(), None);
    let check_partial = clone_local_file(check_origin.path(), Some("blob:none"));
    let check_full_out = Command::new(bin())
        .args(["check", "--root"])
        .arg(check_full.path())
        .args(["--base", &check_base, "--json"])
        .output()
        .unwrap();
    let check_partial_out = Command::new(bin())
        .args(["check", "--root"])
        .arg(check_partial.path())
        .args(["--base", &check_base, "--json"])
        .output()
        .unwrap();
    assert_eq!(check_full_out.status.code(), Some(1));
    assert_eq!(
        check_partial_out.status.code(),
        check_full_out.status.code()
    );
    assert_eq!(stdout(&check_partial_out), stdout(&check_full_out));
    assert_no_partial_clone_note(&String::from_utf8_lossy(&check_full_out.stderr));
    assert_eq!(
        count_partial_clone_notes(&String::from_utf8_lossy(&check_partial_out.stderr)),
        1
    );
}
