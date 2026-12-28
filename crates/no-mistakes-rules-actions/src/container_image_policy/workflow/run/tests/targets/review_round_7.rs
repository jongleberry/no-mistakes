// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn tee_environment_writes_invalidate_inherited_values_in_later_steps() {
    for write in [
        "echo 'IMAGE=redis:tee-env' | tee -a \"$GITHUB_ENV\"",
        "cat image.env | tee -a \"$GITHUB_ENV\"",
    ] {
        let source = format!(
            "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n      - run: {write}\n      - run: docker run \"$IMAGE\"\n"
        );
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{write}: {:?}",
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.findings[0].target.as_deref(),
            Some("unanalyzable"),
            "{write}"
        );
    }
}
