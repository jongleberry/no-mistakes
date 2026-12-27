// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn explicit_entrypoints_decide_whether_container_arguments_are_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run --entrypoint /bin/echo ghcr.io/acme/runner:1 sh -c 'docker pull redis:printed'\n",
        "          docker run --entrypoint /bin/sh ghcr.io/acme/runner:1 -c 'docker pull redis:shell-entrypoint'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:shell-entrypoint")
    );
}

#[test]
fn noexec_flags_after_a_shell_entrypoint_only_check_syntax() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run --entrypoint sh ghcr.io/acme/runner:1 -nc 'docker pull redis:noexec-entrypoint'\n",
        "          docker run --entrypoint sh ghcr.io/acme/runner:1 -c 'docker pull redis:exec-entrypoint'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:exec-entrypoint")
    );
}

#[test]
fn empty_inline_and_unreadable_entrypoints_follow_their_docker_semantics() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run --entrypoint \"\" ghcr.io/acme/runner:1 sh -c 'docker pull redis:cleared-entrypoint'\n",
        "          docker run --entrypoint=/bin/sh ghcr.io/acme/runner:1 -c 'docker pull redis:inline-entrypoint'\n",
        "          docker run --entrypoint \"$MISSING_ENTRYPOINT\" ghcr.io/acme/runner:1 sh -c 'docker pull redis:hidden-entrypoint'\n",
        "          ENTRYPOINT=/bin/sh\n",
        "          docker run --entrypoint \"$ENTRYPOINT\" ghcr.io/acme/runner:1 -c 'docker pull redis:variable-entrypoint'\n",
        "          docker run --entrypoint=$ENTRYPOINT ghcr.io/acme/runner:1 -c 'docker pull redis:inline-variable-entrypoint'\n",
        "          docker run --entrypoint '${{ matrix.entrypoint }}' ghcr.io/acme/runner:1 -c 'docker pull redis:expression-entrypoint'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 6, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:cleared-entrypoint")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:inline-entrypoint")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:hidden-entrypoint")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:variable-entrypoint")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:inline-variable-entrypoint")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:expression-entrypoint")));
}

#[test]
fn env_wrappers_inside_containers_override_container_environment() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    env:\n      OUTER_IMAGE: redis:exec-expanded\n    steps:\n",
        "      - run: |\n",
        "          docker exec -e IMAGE=ghcr.io/acme/exec:1 builder env IMAGE=redis:exec-inner sh -c 'docker run \"$IMAGE\"'\n",
        "          docker exec -e IMAGE=ghcr.io/acme/exec:1 builder env \"IMAGE=$OUTER_IMAGE\" sh -c 'docker run \"$IMAGE\"'\n",
        "          docker run -e IMAGE=ghcr.io/acme/run:1 ghcr.io/acme/runner:1 env IMAGE=redis:run-inner sh -c 'docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:exec-inner")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:exec-expanded")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:run-inner")));
}

#[test]
fn unrelated_container_option_values_are_not_environment_assignments() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run --entrypoint sh -e IMAGE=redis:7 --label '-eIMAGE=ghcr.io/acme/runner:1' ghcr.io/acme/runner:1 -c 'docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}
