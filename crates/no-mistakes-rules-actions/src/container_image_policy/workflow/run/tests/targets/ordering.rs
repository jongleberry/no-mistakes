// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn pipeline_build_is_uncertain_inside_the_pipeline_and_certain_after_it() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:pipeline-order . | docker run redis:pipeline-order\n",
        "          docker run redis:pipeline-order\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("redis:pipeline-order"));
}

#[test]
fn github_env_writes_invalidate_the_inherited_value_in_later_steps() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: echo 'IMAGE=redis:github-env' >> \"$GITHUB_ENV\"\n",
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
fn whole_step_alias_reports_the_alias_use_line() {
    let source = concat!(
        "x-step: &shared\n  run: docker pull redis:aliased-run\n",
        "jobs:\n  test:\n    steps:\n",
        "      - *shared\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 6);
}
