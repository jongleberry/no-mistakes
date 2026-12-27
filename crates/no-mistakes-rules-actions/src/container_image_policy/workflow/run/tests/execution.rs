// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::{indented, scan, workflow};

#[test]
fn timeout_launcher_does_not_hide_docker_uses() {
    let source = workflow(&indented("timeout 30s docker pull redis:timeout-use\n"));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:timeout-use")
    );
}

#[test]
fn timeout_launcher_makes_a_wrapped_build_uncertain() {
    let source = workflow(&indented(
        "timeout 30s docker build -t local.test/timed:1 .\n\
         docker run local.test/timed:1\n\
         timeout 30s sh -c 'docker build -t local.test/nested-timed:1 .'\n\
         docker run local.test/nested-timed:1\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.message.contains("may be local only")));
}

#[test]
fn bulk_image_pruning_invalidates_local_image_proofs() {
    for prune in ["docker image prune -a -f", "docker system prune -a -f"] {
        let source = workflow(&indented(&format!(
            "docker build -t local.test/pruned:1 .\n\
             {prune}\n\
             docker run local.test/pruned:1\n"
        )));
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{prune}: {:?}",
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.findings[0].target.as_deref(),
            Some("unanalyzable"),
            "{prune}"
        );
    }
}

#[test]
fn long_bulk_prune_options_follow_their_boolean_values() {
    let source = workflow(&indented(
        "docker build -t redis:long-prune .\n\
         docker image prune --all --force\n\
         docker run redis:long-prune\n\
         docker build -t redis:long-prune-help .\n\
         docker image prune --help\n\
         docker run redis:long-prune-help\n\
         docker build -t redis:long-prune-false .\n\
         docker image prune --all=false --filter until=24h\n\
         docker run redis:long-prune-false\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0].message.contains("redis:long-prune"));
}

#[test]
fn help_only_invocations_produce_no_docker_execution_facts() {
    let source = workflow(&indented(
        "docker build --help -t redis:help-build .\n\
         docker run redis:help-build\n\
         docker pull --help redis:help-pull\n\
         docker run --help redis:help-run\n\
         docker tag --help local.test/source:1 redis:help-tag\n\
         docker run redis:help-tag\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:help-build")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:help-tag")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:help-pull")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:help-run")));
}

#[test]
fn parallel_bulk_pruning_keeps_image_presence_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - run: docker build -t redis:parallel-prune .\n",
        "          - run: docker image prune -a -f\n",
        "      - run: docker run redis:parallel-prune\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn positional_eval_or_source_words_do_not_make_a_nested_shell_same_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          sh -c 'IMAGE=redis:eval-child' eval\n",
        "          docker run \"$IMAGE\"\n",
        "          sh -c 'IMAGE=redis:source-child' source\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn same_chain_pruning_clears_build_success_proofs() {
    let source = workflow(&indented(
        "docker build -t redis:chain-prune . && { docker image prune -a -f; docker run redis:chain-prune; }\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn exec_replacing_the_shell_makes_later_builds_unreachable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          exec true\n",
        "          docker build -t redis:after-exec .\n",
        "      - run: |\n",
        "          exec -a replacement true\n",
        "          docker build -t redis:after-exec-name .\n",
        "      - run: |\n",
        "          docker run redis:after-exec\n",
        "          docker run redis:after-exec-name\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:after-exec")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:after-exec-name")));
}

#[test]
fn exec_without_a_command_does_not_replace_the_shell() {
    let source = workflow(&indented(
        "exec\n\
         docker build -t redis:after-bare-exec .\n\
         docker run redis:after-bare-exec\n",
    ));
    let diagnostics = scan(&source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn dynamic_exec_commands_make_later_builds_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          exec \"$COMMAND\"\n",
        "          docker build -t redis:after-dynamic-exec .\n",
        "      - run: docker run redis:after-dynamic-exec\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn unexported_docker_target_assignments_do_not_select_the_process_daemon() {
    let source = workflow(&indented(
        "DOCKER_HOST=tcp://remote:2375\n\
         docker build -t redis:unexported-target .\n\
         DOCKER_HOST=tcp://remote:2375 docker run redis:unexported-target\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:unexported-target")
    );
}

#[test]
fn exported_docker_target_assignments_select_the_same_daemon() {
    let source = workflow(&indented(
        "export DOCKER_HOST=tcp://remote:2375\n\
         docker build -t redis:exported-shell-target .\n\
         docker run redis:exported-shell-target\n",
    ));
    let diagnostics = scan(&source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}
