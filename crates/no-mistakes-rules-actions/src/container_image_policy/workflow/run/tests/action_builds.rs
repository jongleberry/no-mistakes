// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn non_building_action_calls_do_not_write_local_images() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          call: check\n",
        "          tags: redis:action-check\n",
        "      - run: docker run redis:action-check\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          call: outline\n",
        "          tags: redis:action-outline\n",
        "      - run: docker run redis:action-outline\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| { finding.target.as_deref() == Some("redis:action-check") }));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| { finding.target.as_deref() == Some("redis:action-outline") }));
}

#[test]
fn unresolved_action_calls_make_later_uses_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          call: ${{ inputs.call }}\n",
        "          tags: redis:action-dynamic-call\n",
        "      - run: docker run redis:action-dynamic-call\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn explicit_action_build_calls_write_local_images() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          call: build\n",
        "          tags: redis:action-build-call\n",
        "      - run: docker run redis:action-build-call\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}
