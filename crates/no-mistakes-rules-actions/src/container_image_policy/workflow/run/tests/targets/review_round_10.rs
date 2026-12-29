// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn data_words_that_look_like_commands_do_not_hide_nested_shells() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker compose exec node sh -c 'docker pull redis:compose-service'\n",
        "          docker compose exec -u node web sh -c 'docker pull redis:compose-user'\n",
        "          find . -name python -exec sh -c 'docker pull redis:find-name' \\;\n",
        "          retry 3 env SHELL=/bin/bash sh -c 'docker pull redis:env-assignment'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    for image in [
        "redis:compose-service",
        "redis:compose-user",
        "redis:find-name",
        "redis:env-assignment",
    ] {
        assert!(diagnostics
            .findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some(image)));
    }
}

#[test]
fn verified_printers_still_hide_their_data_words() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker compose exec web echo sh -c 'docker pull redis:printed-compose'\n",
        "          find . -exec echo sh -c 'docker pull redis:printed-find' \\;\n",
        "          retry 3 env SHELL=/bin/bash echo sh -c 'docker pull redis:printed-env'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn quoted_dynamic_run_option_values_keep_the_image_and_nested_shell_readable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run --rm -v \"$PWD:/work\" redis:outer-volume sh -c 'docker pull redis:inner-volume'\n",
        "          docker run --volume=\"$PWD:/work\" redis:inline-volume\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    for image in [
        "redis:outer-volume",
        "redis:inner-volume",
        "redis:inline-volume",
    ] {
        assert!(diagnostics
            .findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some(image)));
    }
}

#[test]
fn unreadable_pull_options_do_not_hide_the_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker pull --platform \"$BUILDPLATFORM\" redis:pull-platform-dynamic\n",
        "          docker run -v \"$GITHUB_WORKSPACE:/work\" redis:run-volume-dynamic\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:pull-platform-dynamic")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:run-volume-dynamic")));
}

#[test]
fn step_env_overlays_an_unreadable_github_env_write() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: echo -e \"$UNKNOWN_LINE\" >> \"$GITHUB_ENV\"\n",
        "      - env:\n          IMAGE: ghcr.io/acme/step-env:1\n",
        "        run: docker pull \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn action_build_step_env_overlays_a_github_env_write() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: echo 'BUILD_TAG=redis:github-env' >> \"$GITHUB_ENV\"\n",
        "      - uses: docker/build-push-action@v6\n",
        "        env:\n          BUILD_TAG: redis:action-step-env\n",
        "        with:\n          load: true\n          tags: ${{ env.BUILD_TAG }}\n",
        "      - env:\n          BUILD_TAG: redis:action-step-env\n        run: docker run \"${{ env.BUILD_TAG }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn eval_in_a_subshell_or_pipeline_does_not_change_the_outer_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=redis:subshell-actual\n",
        "          ( eval 'IMAGE=ghcr.io/acme/subshell-approved:1' )\n",
        "          docker run \"$IMAGE\"\n",
        "          IMAGE=redis:pipeline-actual\n",
        "          eval 'IMAGE=ghcr.io/acme/pipeline-approved:1' | cat\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:subshell-actual")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:pipeline-actual")));
}

#[test]
fn dynamic_inline_build_and_global_option_values_do_not_hide_the_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build --label=\"build=$BUILD_ID\" -t redis:dynamic-build-option .\n",
        "          docker run redis:dynamic-build-option\n",
        "          docker --log-level=\"$LOG_LEVEL\" run redis:dynamic-global-option\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:dynamic-global-option")
    );
}

#[test]
fn an_unreadable_docker_context_keeps_the_image_operand_readable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker --context=\"$CONTEXT\" run redis:dynamic-context\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:dynamic-context")
    );
}

#[test]
fn a_partially_unreadable_build_output_stays_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --output \"type=docker,$OUTPUT_FIELDS\" -t redis:partial-output .\n",
        "          docker run redis:partial-output\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn shared_expression_metadata_restores_across_many_docker_commands() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build --label \"build_id=${{ github.run_id }}\" -t local_app:1 .\n",
        "          docker --log-level \"${{ vars.LOG_LEVEL }}\" run --label \"env_name=${{ vars.ENV }}\" local_app:1\n",
        "          docker pull --platform \"${{ vars.PLATFORM }}\" redis:shared_pull_tag\n",
        "          docker run --pull=\"${{ vars.PULL_POLICY }}\" redis:pull_policy_tag\n",
        "          docker rmi \"${{ vars.REMOVE_TAG }}_$SUFFIX\"\n",
        "          sh -c 'docker run --name \"worker_1\" redis:nested_shared_tag'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    for expected in ["redis:shared_pull_tag", "redis:nested_shared_tag"] {
        assert!(
            diagnostics
                .findings
                .iter()
                .any(|finding| finding.target.as_deref() == Some(expected)),
            "missing finding for {expected}: {:?}",
            diagnostics.findings
        );
    }
    for restored in [
        "--pull=${{ vars.PULL_POLICY }}",
        "${{ vars.REMOVE_TAG }}_$SUFFIX",
    ] {
        assert!(
            diagnostics.findings.iter().any(|finding| {
                finding.target.as_deref() == Some("unanalyzable")
                    && finding.message.contains(restored)
            }),
            "expected restored expression `{restored}` in diagnostics: {:?}",
            diagnostics.findings
        );
    }
}
