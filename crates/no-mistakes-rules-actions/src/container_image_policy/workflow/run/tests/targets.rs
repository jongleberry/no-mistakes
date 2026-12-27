// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

mod github_env;
mod ordering;
mod regressions;
mod review_round;
mod review_round_10;
mod review_round_5;
mod review_round_6;
mod review_round_7;
mod review_round_8;
mod review_round_9;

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
fn dynamic_nested_scripts_are_unanalyzable_even_with_wrapper_env() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          OUTER=ghcr.io/acme/outer:1\n",
        "          sh -c 'env USES=\"$OUTER\" sh -c \"docker run \\\"$USES\\\"\"'\n",
        "          env OUTER=ghcr.io/acme/outer:1 sh -c 'env USES=\"$OUTER\" sh -c \"docker run \\\"$USES\\\"\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        vec![7, 8]
    );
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
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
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

#[test]
fn workflow_expression_pull_policy_is_unanalyzable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:expression-pull .\n",
        "          docker run --pull=${{ matrix.pull }} redis:expression-pull\n",
        "          docker run --pull \"${{ matrix.pull }}\" redis:expression-pull\n",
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
        .all(|finding| finding.message.contains("--pull")));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.message.contains("${{ matrix.pull }}") && !finding.message.contains("____")
    }));
}

#[test]
fn eval_assignments_propagate_to_the_calling_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: |\n",
        "          eval 'IMAGE=redis:7'\n",
        "          docker run \"$IMAGE\"\n",
        "          if true; then eval 'IMAGE=redis:conditional'; fi\n",
        "          docker run \"$IMAGE\"\n",
        "          eval 'OTHER_IMAGE=$MISSING'\n",
        "          docker run \"$OTHER_IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
    assert_eq!(
        diagnostics.findings[1].target.as_deref(),
        Some("unanalyzable")
    );
    assert_eq!(
        diagnostics.findings[2].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn eval_assignment_is_seen_inside_the_evaluated_script() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: ghcr.io/acme/inherited:1\n",
        "        run: eval 'IMAGE=redis:7; docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn docker_image_and_container_keywords_reach_the_same_subcommands() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker image pull redis:image-pull\n",
        "          docker container run redis:container-run\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:image-pull")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:container-run")));
}

#[test]
fn pull_option_forms_are_scanned_before_the_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker pull -- redis:pull-end\n",
        "          docker pull --platform linux/amd64 redis:pull-platform\n",
        "          docker pull --platform=linux/amd64 redis:pull-inline\n",
        "          docker pull --all-tags -q redis:pull-flags\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    for image in [
        "redis:pull-end",
        "redis:pull-platform",
        "redis:pull-inline",
        "redis:pull-flags",
    ] {
        assert!(diagnostics
            .findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some(image)));
    }
}

#[test]
fn incomplete_and_unknown_operand_options_are_unanalyzable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run --\n",
        "          docker pull\n",
        "          docker run --pull\n",
        "          docker run -v\n",
        "          docker run -z redis:bad-short\n",
        "          docker pull --platform\n",
        "          docker pull --mystery redis:bad-long\n",
        "          docker pull -z redis:bad-pull-short\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 6, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn workflow_expression_docker_targets_do_not_match_local_builds() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker --context ${{ matrix.context }} build -t redis:expression-context .\n",
        "          docker --context ${{ matrix.context }} run redis:expression-context\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:expression-context")
    );
}

#[test]
fn unreadable_shell_text_with_docker_is_unanalyzable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker run 'redis:unclosed\n",
        "      - run: sh -c 'if docker pull redis:nested'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn action_tag_commas_inside_expressions_do_not_split_tags() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: |\n",
        "            ${{ matrix.prefix == 'x,y' && 'local.test/expression:1' }}\n",
        "            local.test/action-after-expression:1,\n",
        "      - run: docker run local.test/action-after-expression:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn docker_cli_context_replaces_environment_and_unknown_inherited_context() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          DOCKER_CONTEXT: builder\n",
        "        run: |\n",
        "          docker --context runner build -t local.test/cli-context:1 .\n",
        "          docker --context runner run local.test/cli-context:1\n",
        "          docker --context other run local.test/cli-context:1\n",
        "      - env:\n          DOCKER_CONTEXT: ${{ matrix.context }}\n",
        "        run: |\n",
        "          docker --context runner build -t local.test/override-unknown:1 .\n",
        "          docker --context runner run local.test/override-unknown:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("local.test/cli-context:1")
    );
}

#[test]
fn eval_text_in_another_commands_arguments_is_not_executed() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          python -c 'import sys; print(sys.argv[1:])' eval 'docker pull redis:python-argument'\n",
        "          eval 'docker pull redis:direct-eval'\n",
        "          command eval 'docker pull redis:command-eval'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:direct-eval")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:command-eval")));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:python-argument")));
}
