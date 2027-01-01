#[test]
fn controlled_symbol_index_reentry_completes_with_known_dependencies() {
    const CHILD: &str = "NO_MISTAKES_SYMBOL_REENTRY_CHILD";
    const TEST: &str = concat!(
        "analyze_project::domain_parity_tests::",
        "controlled_symbol_index_reentry_completes_with_known_dependencies"
    );
    if std::env::var_os(CHILD).is_none() {
        use wait_timeout::ChildExt;
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--nocapture"])
            .env(CHILD, "1")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        eprintln!("controlled reentry child pid: {}", child.id());
        // 100 instrumented child runs at nice 19 sharing a CPU with three busy
        // processes had a 15.76 s p99. Allow twice that for scheduling jitter.
        let deadline = std::time::Duration::from_secs(32);
        let outcome = child.wait_timeout(deadline);
        // Always reap before asserting, including timeout/errors; exited children are harmless.
        let _ = child.kill();
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stage = stderr
            .lines()
            .rev()
            .find_map(|line| line.strip_prefix("reentry stage: "))
            .unwrap_or("child startup");
        assert!(
            matches!(outcome, Ok(Some(status)) if status.success()),
            "controlled reentry child failed during {stage} (deadline {deadline:?}): {outcome:?}\n{stdout}{stderr}"
        );
        assert!(
            stdout.contains("1 passed"),
            "controlled reentry child did not run the test: {stdout}"
        );
        return;
    }

    // Scheduling control only: reuse the real saved fixture and actual reports.
    // This does not claim to reproduce the historical unmodified CI schedule.
    eprintln!("reentry stage: fixture and pool setup");
    let root = repo_fixture(&["fixtures", "performance", "core-analysis"]);
    let options = json!({
        "root": root,
        "tsconfig": root.join("tsconfig.json"),
        "reports": [
            {"id": "symbol-dependents", "type": "dependents", "files": [{"file": "packages/core/src/index.ts", "symbol": "CoreValue"}], "relationships": ["all"]},
            {"id": "dependencies", "type": "dependencies", "files": ["src/app.tsx"], "relationships": ["all"]}
        ]
    });
    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    eprintln!("reentry stage: analyze_project with shared symbol index reentry");
    let (output, yields) = pool.install(|| {
        no_mistakes::codebase::dependencies::shared_symbol_index_reentry_tests::with_one_yield(|| {
            no_mistakes::ast::with_request_parse_cache(|| {
                analyze_project_json_impl(crate::options::test_json_arg(options))
            })
            .unwrap()
        })
    });
    eprintln!("reentry stage: dependency assertions");
    assert_eq!(yields, 1, "the real shared index initializer must consume the hook");
    let reports = report_results(&output);
    assert_eq!(reports.len(), 2);
    assert_eq!(
        reports[1]["files"],
        json!([
            {"path": "packages/core/src/index.ts", "depth": 1, "via": ["import", "type-import"], "roles": ["compiler", "runtime"]},
            {"path": "src/button.tsx", "depth": 1, "via": ["import", "react-render"], "roles": ["compiler", "runtime"]}
        ])
    );
    eprintln!("reentry stage: child shutdown");
}
