use super::scan;

#[test]
fn action_build_local_images_follow_their_docker_context() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: local.test/action:1\n",
        "      - run: docker run local.test/action:1\n",
        "      - run: docker pull local.test/action:1\n",
        "      - uses: docker/build-push-action@v6\n",
        "        env:\n          DOCKER_CONTEXT: builder\n",
        "        with:\n",
        "          load: true\n",
        "          tags: local.test/action-context:1\n",
        "      - env:\n          DOCKER_CONTEXT: runner\n",
        "        run: docker run local.test/action-context:1\n",
        "      - env:\n          DOCKER_CONTEXT: builder\n",
        "        run: docker run local.test/action-context:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("local.test/action:1")
    );
    assert_eq!(
        diagnostics.findings[1].target.as_deref(),
        Some("local.test/action-context:1")
    );
}
