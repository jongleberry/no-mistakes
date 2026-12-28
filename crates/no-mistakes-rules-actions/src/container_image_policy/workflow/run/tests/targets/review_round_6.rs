// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn an_unreachable_sourced_noexec_write_does_not_hide_later_images() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          source /dev/stdin <<< 'return 0; set -n'\n",
        "          docker pull redis:unreachable-noexec\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:unreachable-noexec")
    );
}

#[test]
fn a_shadowed_exit_does_not_prove_shell_termination() {
    let shadowed = scan(concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          exit() { :; }\n",
        "          exit 0\n",
        "          docker pull redis:function-shadow-exit\n",
    ));
    assert_eq!(shadowed.findings.len(), 1, "{:?}", shadowed.findings);
    assert_eq!(
        shadowed.findings[0].target.as_deref(),
        Some("redis:function-shadow-exit")
    );

    let bypassed = scan(concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          exit() { :; }\n",
        "          command exit 0\n",
        "          docker pull redis:command-exit\n",
    ));
    assert!(bypassed.findings.is_empty(), "{:?}", bypassed.findings);
}

#[test]
fn the_final_buildx_load_value_decides_whether_load_adds_a_docker_export() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --load --load=false --output=type=local,dest=out -t redis:final-load-false .\n",
        "          docker run redis:final-load-false\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:final-load-false")
    );
}
