// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn bracket_env_expressions_resolve_as_local_image_identity() {
    let source = concat!(
        "env:\n  IMAGE: redis:bracket-env\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: ${{ env['IMAGE'] }}\n",
        "      - run: docker run \"${{ env['IMAGE'] }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn changing_step_output_expressions_do_not_match_as_identity() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - id: image\n",
        "        run: echo value=redis:step-output >> \"$GITHUB_OUTPUT\"\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: ${{ steps.image.outputs.value }}\n",
        "      - run: docker run \"${{ steps.image.outputs.value }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn matrix_expressions_keep_a_stable_job_identity() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: ${{ matrix.image }}\n",
        "      - run: docker run \"${{ matrix.image }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn shell_assignments_do_not_rewrite_interpolated_env_expressions() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: local.test/interpolated:1\n",
        "        run: |\n",
        "          IMAGE=redis:shell-value\n",
        "          docker build -t \"${{ env.IMAGE }}\" .\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:shell-value")
    );
}

#[test]
fn step_specific_github_action_expressions_do_not_match_as_identity() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: local:${{ github.action }}\n",
        "      - run: docker run \"local:${{ github.action }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn uppercase_step_specific_github_action_expressions_do_not_match_as_identity() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: local:${{ github.ACTION }}\n",
        "      - run: docker run \"local:${{ github.ACTION }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}
