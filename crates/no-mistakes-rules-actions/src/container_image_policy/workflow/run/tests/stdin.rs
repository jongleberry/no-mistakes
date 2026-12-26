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

#[test]
fn stdin_shell_assignments_stay_inside_the_child_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          bash <<'EOF'\n",
        "          IMAGE=redis:stdin-child\n",
        "          docker run \"$IMAGE\"\n",
        "          EOF\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:stdin-child")
    );
}

#[test]
fn piped_stdin_shell_assignments_stay_inside_the_child_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          cat <<'EOF' | sh\n",
        "          IMAGE=redis:stdin-pipe\n",
        "          docker run \"$IMAGE\"\n",
        "          EOF\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:stdin-pipe")
    );
}

#[test]
fn stdin_shell_assignments_do_not_hide_an_outer_disallowed_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: redis:stdin-outer\n",
        "        run: |\n",
        "          bash <<'EOF'\n",
        "          IMAGE=ghcr.io/acme/stdin-child:1\n",
        "          EOF\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:stdin-outer")
    );
}
