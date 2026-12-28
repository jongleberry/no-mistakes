// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn set_errexit_restores_and_scopes_runtime_state() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set +e\n",
        "          docker build -t redis:errexit-open .\n",
        "          docker run redis:errexit-open\n",
        "          set -e\n",
        "          docker build -t redis:errexit-restored .\n",
        "          docker run redis:errexit-restored\n",
        "          (set +e)\n",
        "          docker build -t redis:after-errexit-subshell .\n",
        "          docker run redis:after-errexit-subshell\n",
        "          sh -c 'set +e'\n",
        "          docker build -t redis:after-nested-errexit .\n",
        "          docker run redis:after-nested-errexit\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("redis:errexit-open"));
    assert!(!diagnostics.findings.iter().any(|finding| {
        finding.message.contains("redis:errexit-restored")
            || finding.message.contains("redis:after-errexit-subshell")
            || finding.message.contains("redis:after-nested-errexit")
    }));
}

#[test]
fn isolated_errexit_writes_do_not_reach_the_calling_shell() {
    for write in ["set +e | cat", "set +e &", "out=$(set +e)"] {
        let source = format!(
            "on: push\njobs:\n  test:\n    steps:\n      - shell: bash\n        run: |\n          {write}\n          docker build -t redis:isolated-errexit .\n          docker run redis:isolated-errexit\n"
        );
        let diagnostics = scan(&source);
        assert!(
            diagnostics.findings.is_empty(),
            "{write}: {:?}",
            diagnostics.findings
        );
    }
}
