// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn a_tee_environment_write_invalidates_the_inherited_value_in_later_steps() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: echo 'IMAGE=redis:tee-env' | tee -a \"$GITHUB_ENV\"\n",
        "      - run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}
