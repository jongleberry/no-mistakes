// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn shell_input_nested_commands_are_checked() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          cat <<'EOF' | sh\n",
        "          docker pull redis:quoted-heredoc\n",
        "          EOF\n",
        "          cat <<EOF | sh\n",
        "          docker pull redis:$MISSING\n",
        "          EOF\n",
        "          sh <<< 'docker pull redis:herestring'\n",
        "          echo 'docker pull redis:echoed' | sh\n",
        "          printf 'docker pull redis:printed\\n' | sh\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 5, "{:?}", diagnostics.findings);
    for image in [
        "redis:quoted-heredoc",
        "redis:herestring",
        "redis:echoed",
        "redis:printed",
    ] {
        assert!(
            diagnostics
                .findings
                .iter()
                .any(|finding| finding.target.as_deref() == Some(image)),
            "{image}: {:?}",
            diagnostics.findings
        );
    }
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
}
