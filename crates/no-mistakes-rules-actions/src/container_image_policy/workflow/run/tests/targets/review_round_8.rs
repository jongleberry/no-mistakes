// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn split_build_option_expansion_makes_later_use_unanalyzable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          BUILD_FLAGS='--output=type=local,dest=out --progress=plain'\n",
        "          docker build -t redis:split-build-flags $BUILD_FLAGS .\n",
        "          docker run redis:split-build-flags\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn docker_exporter_context_makes_later_use_unanalyzable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --output type=docker,context=other -t redis:exporter-context .\n",
        "          docker run redis:exporter-context\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn split_ssh_shell_commands_are_not_read_twice() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: ssh build-host sh -c 'docker pull redis:ssh-split-command'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:ssh-split-command")
    );
}
