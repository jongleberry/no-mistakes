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
