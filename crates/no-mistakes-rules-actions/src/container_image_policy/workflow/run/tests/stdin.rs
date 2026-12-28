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

#[test]
fn shell_names_in_printed_arguments_do_not_consume_stdin() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          printf '%s\\n' bash <<< 'docker pull redis:argument-only'\n",
    );
    let diagnostics = scan(source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn container_exec_stdin_requires_interactive_mode() {
    let closed = scan(concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker exec builder sh <<< 'docker pull redis:closed-input'\n",
    ));
    assert!(closed.findings.is_empty(), "{:?}", closed.findings);

    let interactive = scan(concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker exec -i builder sh <<< 'docker pull redis:interactive-input'\n",
    ));
    assert_eq!(interactive.findings.len(), 1, "{:?}", interactive.findings);
    assert_eq!(
        interactive.findings[0].target.as_deref(),
        Some("redis:interactive-input")
    );
}

#[test]
fn container_run_and_kubectl_stdin_require_interactive_mode() {
    for (consumer, image) in [
        (
            "docker run ghcr.io/acme/runner:1 sh",
            "redis:run-closed-input",
        ),
        ("kubectl exec pod -- sh", "redis:kubectl-closed-input"),
    ] {
        let diagnostics = scan(&format!(
            "on: push\njobs:\n  test:\n    steps:\n      - run: {consumer} <<< 'docker pull {image}'\n",
        ));
        assert!(
            diagnostics.findings.is_empty(),
            "{consumer}: {:?}",
            diagnostics.findings
        );
    }
    for (consumer, image) in [
        (
            "docker run -i ghcr.io/acme/runner:1 sh",
            "redis:run-interactive-input",
        ),
        (
            "kubectl exec -i pod -- sh",
            "redis:kubectl-interactive-input",
        ),
    ] {
        let diagnostics = scan(&format!(
            "on: push\njobs:\n  test:\n    steps:\n      - run: {consumer} <<< 'docker pull {image}'\n",
        ));
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{consumer}: {:?}",
            diagnostics.findings
        );
        assert_eq!(diagnostics.findings[0].target.as_deref(), Some(image));
    }
}

#[test]
fn shell_entrypoint_container_run_consumes_standard_input() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run -i --entrypoint sh ghcr.io/acme/runner:1 <<'EOF'\n",
        "          docker pull redis:entrypoint-stdin\n",
        "          EOF\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:entrypoint-stdin")
    );

    for args in [
        "-c 'echo syntax-only'",
        "-nc 'echo syntax-only'",
        "script.sh",
    ] {
        let diagnostics = scan(&format!(
            "on: push\njobs:\n  test:\n    steps:\n      - run: |\n          docker run -i --entrypoint sh ghcr.io/acme/runner:1 {args} <<'EOF'\n          docker pull redis:entrypoint-stdin-closed\n          EOF\n"
        ));
        assert!(
            diagnostics.findings.is_empty(),
            "{args}: {:?}",
            diagnostics.findings
        );
    }
}

#[test]
fn xargs_consumes_standard_input_as_arguments() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          xargs sh <<< 'docker pull redis:xargs-input'\n",
    );
    let diagnostics = scan(source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn sudo_login_shell_still_reads_standard_input() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          sudo -i <<< 'docker pull redis:sudo-input'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:sudo-input")
    );
}

#[test]
fn transformed_pipeline_input_is_uncertain_but_cat_is_transparent() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          echo 'docker pull redis:pipeline-blocked' | head -n 0 | sh\n",
        "          echo 'docker pull redis:pipeline-cat' | cat | sh\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:pipeline-cat")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:pipeline-blocked")));
}

#[test]
fn unquoted_heredoc_expansion_is_not_reexpanded_in_the_child() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=ghcr.io/acme/heredoc-caller:1\n",
        "          bash <<EOF\n",
        "          IMAGE=redis:heredoc-child\n",
        "          docker run \"$IMAGE\"\n",
        "          EOF\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("expanded by its caller"));
}

#[test]
fn printed_pipeline_expansion_is_not_reexpanded_in_the_child() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=ghcr.io/acme/pipeline-caller:1\n",
        "          printf '%s\\n' 'IMAGE=redis:pipeline-child' \"docker run $IMAGE\" | bash\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("expanded by its caller"));
}

#[test]
fn process_substitution_expansion_is_not_reexpanded_in_the_child() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=ghcr.io/acme/process-caller:1\n",
        "          bash <(printf '%s\\n' 'IMAGE=redis:process-child' \"docker run $IMAGE\")\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("expanded by its caller"));
}

#[test]
fn literal_process_substitution_text_stays_readable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: bash <(printf 'docker pull redis:process-literal\\n')\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:process-literal")
    );
}

#[test]
fn sourced_stdin_assignments_update_the_calling_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          source /dev/stdin <<< 'IMAGE=redis:sourced-stdin'\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:sourced-stdin")
    );
}

#[test]
fn dot_sourced_stdin_assignments_update_the_calling_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          . /dev/stdin <<< 'IMAGE=redis:dot-sourced-stdin'\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:dot-sourced-stdin")
    );
}

#[test]
fn conditional_sourced_stdin_invalidates_the_inherited_binding() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          if true; then source /dev/stdin <<< 'IMAGE=redis:conditional-source'; fi\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}
