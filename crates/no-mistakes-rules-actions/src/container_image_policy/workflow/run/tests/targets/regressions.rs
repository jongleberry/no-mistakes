// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn pipeline_pruning_invalidates_deferred_build_certainty() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          docker build -t redis:pipeline-prune . | docker image prune -a -f\n",
        "          docker run redis:pipeline-prune\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn explicit_hosts_survive_default_context_changes() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker context use builder\n",
        "          docker --host unix:///var/run/docker.sock build -t redis:context-host .\n",
        "          docker --host unix:///var/run/docker.sock run redis:context-host\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn shell_positional_names_are_not_ssh_boundaries() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          bash -ec 'docker build -t redis:shell-name .' ssh\n",
        "          docker run redis:shell-name\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn process_substitution_builds_do_not_prove_image_creation() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          true <(docker build -t redis:process-substitution .)\n",
        "          docker run redis:process-substitution\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn noexec_nested_shells_do_not_create_execution_facts() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          bash -nec 'docker build -t redis:noexec .'\n",
        "          docker run redis:noexec\n",
        "          bash -o noexec -c 'docker build -t redis:noexec-option .'\n",
        "          docker run redis:noexec-option\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:noexec")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:noexec-option")));
}

#[test]
fn runtime_noexec_suppresses_later_shell_facts() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set -n\n",
        "          docker pull redis:runtime-noexec-cluster\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set -o noexec\n",
        "          docker pull redis:runtime-noexec-option\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          eval 'set -n'\n",
        "          docker pull redis:runtime-noexec-eval\n",
        "      - run: |\n",
        "          builtin set -n\n",
        "          docker pull redis:runtime-noexec-builtin\n",
        "      - run: |\n",
        "          command set -o noexec\n",
        "          docker pull redis:runtime-noexec-command\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn subshell_noexec_does_not_silence_the_calling_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          (set -n; docker pull redis:inside-noexec-subshell)\n",
        "          sh -c 'docker pull redis:nested-after-noexec-subshell'\n",
        "          docker pull redis:after-noexec-subshell\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:nested-after-noexec-subshell")
    );
    assert_eq!(
        diagnostics.findings[1].target.as_deref(),
        Some("redis:after-noexec-subshell")
    );
}

#[test]
fn uncertain_runtime_noexec_makes_later_uses_unanalyzable() {
    for write in [
        "if [ -n \"$CI\" ]; then set -n; fi",
        "FLAGS=-n\n          set \"$FLAGS\"",
    ] {
        let source = concat!(
            "on: push\njobs:\n  test:\n    steps:\n",
            "      - run: |\n",
            "          ",
        );
        let source = format!("{source}{write}\n          docker pull redis:uncertain-noexec\n");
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
        assert!(
            diagnostics.findings[0].message.contains("set -n"),
            "{write}"
        );
    }
}

#[test]
fn isolated_or_deferred_noexec_does_not_silence_later_facts() {
    for write in ["set -n | cat", "set -n &", "out=$(set -n)"] {
        let source = format!(
            "on: push\njobs:\n  test:\n    steps:\n      - run: |\n          {write}\n          docker pull redis:after-isolated-noexec\n"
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
            Some("redis:after-isolated-noexec"),
            "{write}"
        );
    }
}

#[test]
fn runtime_noexec_stays_inside_a_nested_shell() {
    for nested in [
        "bash -c 'set -n; docker pull redis:nested-runtime-noexec'",
        "ssh host 'set -n; docker pull redis:nested-runtime-noexec'",
        "docker exec container sh -c 'set -n; docker pull redis:nested-runtime-noexec'",
    ] {
        let source = format!(
            "on: push\njobs:\n  test:\n    steps:\n      - run: |\n          {nested}\n          docker pull redis:outer-after-nested-noexec\n"
        );
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{nested}: {:?}",
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.findings[0].target.as_deref(),
            Some("redis:outer-after-nested-noexec"),
            "{nested}"
        );
    }
}

#[test]
fn shell_template_noexec_suppresses_the_whole_step() {
    for template in ["bash -ne {0}", "bash -e -o noexec {0}"] {
        let source = format!(
            "on: push\njobs:\n  test:\n    steps:\n      - shell: {template}\n        run: docker build -t redis:shell-template-noexec .\n      - run: docker run redis:shell-template-noexec\n"
        );
        let diagnostics = scan(&source);
        assert!(
            diagnostics.findings.iter().any(|finding| {
                finding.target.as_deref() == Some("redis:shell-template-noexec")
                    && finding.message.contains("not from an allowed registry")
            }),
            "{template}: {:?}",
            diagnostics.findings
        );
    }
}

#[test]
fn same_shell_wrappers_invalidate_written_bindings() {
    for write in [
        "builtin printf -v IMAGE '%s' redis:wrapped-write",
        "command read IMAGE <<< redis:wrapped-write",
        "builtin unset IMAGE",
    ] {
        let source = format!(
            "on: push\njobs:\n  test:\n    env:\n      IMAGE: ghcr.io/acme/runner:1\n    steps:\n      - run: |\n          {write}\n          docker run \"$IMAGE\"\n"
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

#[test]
fn pathed_printf_does_not_write_the_calling_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    env:\n      IMAGE: ghcr.io/acme/runner:1\n    steps:\n",
        "      - run: |\n",
        "          /usr/bin/printf -v IMAGE '%s' redis:pathed-write\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn unread_sourced_files_invalidate_shell_bindings() {
    for source_command in ["source ./image-env.sh", ". ./image-env.sh"] {
        let source = format!(
            "on: push\njobs:\n  test:\n    env:\n      IMAGE: ghcr.io/acme/runner:1\n    steps:\n      - run: |\n          {source_command}\n          docker run \"$IMAGE\"\n"
        );
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{source_command}: {:?}",
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.findings[0].target.as_deref(),
            Some("unanalyzable"),
            "{source_command}"
        );
    }
}

#[test]
fn context_use_follows_the_effective_shell_environment() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          FLAGS=--debug\n",
        "          docker \"$FLAGS\" context use builder\n",
        "          docker build -t redis:context-env .\n",
        "          docker \"$FLAGS\" context use runner\n",
        "          docker run redis:context-env\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:context-env")
    );
}

#[test]
fn uncertain_context_subcommands_invalidate_default_target_identity() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:uncertain-context-subcommand .\n",
        "          docker \"$SUBCOMMAND\" use builder\n",
        "          docker run redis:uncertain-context-subcommand\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:uncertain-context-subcommand")));
}

#[test]
fn removals_with_unknown_targets_invalidate_local_presence() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:unknown-removal .\n",
        "          docker --host \"${{ inputs.host }}\" image rm redis:unknown-removal\n",
        "          docker run redis:unknown-removal\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn subshell_pipefail_does_not_apply_to_the_parent_pipeline() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          (set -o pipefail)\n",
        "          docker build -t redis:subshell-pipefail-write . | cat\n",
        "          docker run redis:subshell-pipefail-write\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("redis:subshell-pipefail-write"));
}

#[test]
fn subshell_pipefail_inherits_the_outer_shell_state() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          set -o pipefail\n",
        "          (docker build -t redis:inherited-pipefail . | cat)\n",
        "          docker run redis:inherited-pipefail\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn nested_subshells_inherit_an_outer_subshell_pipefail_write() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          (set -o pipefail; (docker build -t redis:nested-inherited-pipefail . | cat))\n",
        "          docker run redis:nested-inherited-pipefail\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings, Vec::new());
}

#[test]
fn a_definite_exit_makes_a_later_build_unreachable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          exit 0\n",
        "          docker build -t redis:after-exit .\n",
        "      - run: docker run redis:after-exit\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:after-exit")
    );
}

#[test]
fn a_conditional_exit_makes_a_later_build_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          [ -n \"$SKIP_BUILD\" ] && exit 0\n",
        "          docker build -t redis:after-conditional-exit .\n",
        "      - run: docker run redis:after-conditional-exit\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("redis:after-conditional-exit"));
}

#[test]
fn exits_scope_nested_shell_builds() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          sh -c 'exit 0; docker build -t redis:nested-after-exit .'\n",
        "          exit 0\n",
        "          sh -c 'docker build -t redis:outer-after-exit .'\n",
        "      - run: |\n",
        "          docker run redis:nested-after-exit\n",
        "          docker run redis:outer-after-exit\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:nested-after-exit")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:outer-after-exit")));
}

#[test]
fn child_shell_exits_do_not_terminate_their_subshell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          (exit 0 | cat; docker build -t redis:exit-in-pipeline .)\n",
        "          (exit 0 & docker build -t redis:exit-in-background .)\n",
        "      - run: |\n",
        "          docker run redis:exit-in-pipeline\n",
        "          docker run redis:exit-in-background\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings, Vec::new());
}

#[test]
fn subshell_exit_does_not_terminate_the_calling_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          (exit 0; docker build -t redis:exit-inside-subshell .)\n",
        "          docker run redis:exit-inside-subshell\n",
        "          (exit 0)\n",
        "          docker build -t redis:exit-outside-subshell .\n",
        "          docker run redis:exit-outside-subshell\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:exit-inside-subshell")
    );
}

#[test]
fn quoted_csv_exporter_destinations_do_not_load_the_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --output 'type=docker,\"dest=out.tar\"' -t redis:quoted-docker-file .\n",
        "          docker run redis:quoted-docker-file\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:quoted-docker-file")
    );
}
