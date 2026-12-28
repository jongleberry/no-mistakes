// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn an_inner_sourced_return_does_not_end_the_outer_sourced_script() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          source /dev/stdin <<< 'source /dev/stdin <<< \"return 0\"; docker pull redis:inner-source-return'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:inner-source-return")
    );
}

#[test]
fn assignments_after_a_sourced_return_do_not_update_the_calling_shell() {
    let source = concat!(
        "env:\n  IMAGE: redis:inherited\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          source /dev/stdin <<< 'return 0; IMAGE=ghcr.io/acme/unreachable-source-assignment:1'\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:inherited")
    );
}

#[test]
fn docker_context_overrides_the_environment_host_in_target_identity() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          DOCKER_HOST=tcp://unused-a:2375 docker --context builder build -t redis:context-env-host .\n",
        "          DOCKER_HOST=tcp://unused-b:2375 docker --context builder run redis:context-env-host\n",
    );
    let diagnostics = scan(source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn an_environment_host_outranks_environment_contexts_in_target_identity() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          DOCKER_CONTEXT=one DOCKER_HOST=tcp://same:2375 docker build -t redis:env-host-precedence .\n",
        "          DOCKER_CONTEXT=two DOCKER_HOST=tcp://same:2375 docker run redis:env-host-precedence\n",
    );
    let diagnostics = scan(source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn stderr_redirects_do_not_replace_stdout_environment_file_writes() {
    let source = concat!(
        "env:\n  IMAGE: ghcr.io/acme/inherited:1\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: echo 'IMAGE=redis:stderr-redirect' >> \"$GITHUB_ENV\" 2>/dev/null\n",
        "      - run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn environment_file_writes_follow_descriptor_duplication_order() {
    let suppressed = scan(concat!(
        "env:\n  IMAGE: redis:inherited\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: echo 'IMAGE=ghcr.io/acme/redirected:1' >> \"$GITHUB_ENV\" >&2\n",
        "      - run: docker run \"$IMAGE\"\n",
    ));
    assert_eq!(suppressed.findings.len(), 1, "{:?}", suppressed.findings);
    assert_eq!(
        suppressed.findings[0].target.as_deref(),
        Some("redis:inherited")
    );

    let duplicated = scan(concat!(
        "env:\n  IMAGE: redis:inherited\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: echo 'IMAGE=ghcr.io/acme/redirected:1' 2>> \"$GITHUB_ENV\" >&2\n",
        "      - run: docker run \"$IMAGE\"\n",
    ));
    assert_eq!(duplicated.findings.len(), 1, "{:?}", duplicated.findings);
    assert_eq!(
        duplicated.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}
