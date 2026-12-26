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

#[test]
fn env_wrapper_docker_contexts_select_the_same_daemon() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          env DOCKER_CONTEXT=runner docker build -t local.test/env-context:1 .\n",
        "          env DOCKER_CONTEXT=runner docker run local.test/env-context:1\n",
        "          env DOCKER_CONTEXT=other docker run local.test/env-context:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("local.test/env-context:1")
    );
}

#[test]
fn env_wrapper_assignments_reach_nested_shells() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          env IMAGE=redis:wrapped sh -c 'docker run \"$IMAGE\"'\n",
        "          env IMAGE=ghcr.io/acme/wrapped:1 sh -c 'docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:wrapped")
    );
}

#[test]
fn env_wrapper_effects_are_applied_conservatively() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: redis:inherited\n",
        "        run: |\n",
        "          env -i IMAGE=ghcr.io/acme/clean:1 sh -c 'docker run \"$IMAGE\"'\n",
        "          env --unset=IMAGE sh -c 'docker run \"$IMAGE\"'\n",
        "          env --unset=$UNKNOWN sh -c 'docker run \"$IMAGE\"'\n",
        "          env -u \"$UNKNOWN\" sh -c 'docker run \"$IMAGE\"'\n",
        "          env IMAGE=$MISSING sh -c 'docker run \"$IMAGE\"'\n",
        "          env IMAGE=${{ matrix.approved }} sh -c 'docker run \"$IMAGE\"'\n",
        "          env QUOTED='${{ matrix.approved }}' sh -c 'docker run \"$QUOTED\"'\n",
        "          env 'WHOLE=${{ matrix.approved }}' sh -c 'docker run \"$WHOLE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn env_wrapper_assignment_values_expand_in_the_calling_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          OUTER=ghcr.io/acme/outer:1\n",
        "          env USES_OUTER=\"$OUTER\" sh -c 'docker run \"$USES_OUTER\"'\n",
        "          env FIRST=ghcr.io/acme/first:1 SECOND=\"$FIRST\" sh -c 'docker run \"$SECOND\"'\n",
        "          PREFIX=ghcr.io/acme/prefix:1 env WRAPPER=\"$PREFIX\" sh -c 'docker run \"$WRAPPER\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn single_quoted_env_wrapper_values_stay_literal() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          OUTER=ghcr.io/acme/outer:1\n",
        "          env LITERAL='$OUTER' sh -c 'docker run \"$LITERAL\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn env_wrapper_expansion_resets_at_each_shell_boundary() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          OUTER=ghcr.io/acme/outer:1\n",
        "          sh -c 'env USES=\"$OUTER\" sh -c \"docker run \\\"$USES\\\"\"'\n",
        "          env OUTER=ghcr.io/acme/outer:1 sh -c 'env USES=\"$OUTER\" sh -c \"docker run \\\"$USES\\\"\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert_eq!(diagnostics.findings[0].line, 7);
}

#[test]
fn conditional_or_function_builds_do_not_grant_a_certain_local_exemption() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          if false; then docker build -t redis:conditional .; fi\n",
        "          docker run redis:conditional\n",
        "          build_it() { docker build -t redis:function .; }\n",
        "          docker run redis:function\n",
        "          false && docker build -t redis:logical .\n",
        "          docker run redis:logical\n",
        "          docker build -t redis:pipeline . | cat\n",
        "          docker run redis:pipeline\n",
        "          (docker build -t redis:subshell .)\n",
        "          docker run redis:subshell\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("redis:conditional")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("redis:function")));
}

#[test]
fn conditional_steps_do_not_exempt_later_uses_but_still_match_their_own_step() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - if: ${{ matrix.experimental }}\n",
        "        run: |\n",
        "          docker build -t redis:step .\n",
        "          docker run redis:step\n",
        "      - run: docker run redis:step\n",
        "      - if: ${{ matrix.experimental }}\n",
        "        uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: redis:action-step\n",
        "      - run: docker run redis:action-step\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("redis:step")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("redis:action-step")));
}

#[test]
fn repeated_conditional_step_builds_still_match_their_own_step() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - if: ${{ matrix.first }}\n",
        "        run: docker build -t redis:repeat .\n",
        "      - if: ${{ matrix.second }}\n",
        "        run: |\n",
        "          docker build -t redis:repeat .\n",
        "          docker run redis:repeat\n",
        "      - run: docker run redis:repeat\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn loop_variables_do_not_keep_the_inherited_environment() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          for IMAGE in redis:7; do docker run \"$IMAGE\"; done\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}
