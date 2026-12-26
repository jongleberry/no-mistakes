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
