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
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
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
    for write in ["set -n | cat", "( set -n )", "set -n &", "out=$(set -n)"] {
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
            Some("unanalyzable"),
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
