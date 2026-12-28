// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests/builds.rs
use super::scan;

#[test]
fn an_unquoted_single_field_value_matches_a_local_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:padded-value .\n",
        "          IMAGE=' redis:padded-value '\n",
        "          docker run $IMAGE\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn a_quoted_padded_value_keeps_its_whitespace() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:quoted-padded-value .\n",
        "          IMAGE=' redis:quoted-padded-value '\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
}

#[test]
fn an_unquoted_single_field_build_tag_matches_a_literal_use() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=' redis:padded-build '\n",
        "          docker build -t $IMAGE .\n",
        "          docker run redis:padded-build\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}
