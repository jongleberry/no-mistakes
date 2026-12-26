// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn splitting_run_option_values_make_the_operand_boundary_unanalyzable() {
    let source = concat!(
        "env:\n  NAME_PARTS: cache extra\n  VOLUME_PARTS: a:b c:d\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run --name $NAME_PARTS redis:long-boundary\n",
        "          docker run -v $VOLUME_PARTS redis:short-boundary\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.message.contains("cannot be read")));
}

#[test]
fn splitting_pull_option_values_make_the_operand_boundary_unanalyzable() {
    let source = concat!(
        "env:\n  PLATFORM_PARTS: linux/amd64 extra\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker pull --platform $PLATFORM_PARTS redis:pull-boundary\n",
        "          docker pull --platform $UNKNOWN_PLATFORM redis:pull-unknown\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.message.contains("cannot be read")));
}
