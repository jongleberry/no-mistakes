// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn pipeline_build_is_uncertain_without_pipefail() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:pipeline-order . | docker run redis:pipeline-order\n",
        "          docker run redis:pipeline-order\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("redis:pipeline-order"));
}

#[test]
fn explicit_bash_pipefail_makes_a_pipeline_build_certain_after_it() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          docker build -t redis:pipeline-pipefail . | cat\n",
        "          docker run redis:pipeline-pipefail\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn disabled_pipefail_makes_a_pipeline_build_uncertain_after_it() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set +o pipefail\n",
        "          docker build -t redis:pipeline-no-pipefail . | cat\n",
        "          docker run redis:pipeline-no-pipefail\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn restored_pipefail_restores_pipeline_build_certainty() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set +o pipefail\n",
        "          set -o pipefail\n",
        "          docker build -t redis:pipeline-restored . | cat\n",
        "          docker run redis:pipeline-restored\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn conditional_pipefail_opt_in_does_not_make_a_build_certain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          if [ -n \"$PIPEFAIL\" ]; then\n",
        "            set -o pipefail\n",
        "          fi\n",
        "          docker build -t redis:pipeline-conditional-pipefail . | cat\n",
        "          docker run redis:pipeline-conditional-pipefail\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn final_pipeline_stage_build_is_certain_without_pipefail() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          cat Dockerfile | docker build -t redis:pipeline-final -\n",
        "          docker run redis:pipeline-final\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn pipeline_removals_prevent_later_deferred_build_certainty() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          docker image rm redis:pipeline-removal | docker build -t redis:pipeline-removal .\n",
        "          docker run redis:pipeline-removal\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn nested_pipefail_opt_in_does_not_apply_to_the_outer_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          sh -c 'set -o pipefail'\n",
        "          docker build -t redis:pipeline-script-pipefail . | cat\n",
        "          docker run redis:pipeline-script-pipefail\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
}

#[test]
fn and_chain_build_failures_make_later_uses_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:and-chain . && echo built\n",
        "          docker run redis:and-chain\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn and_chain_success_continuation_proves_the_build_for_that_use_only() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:and-use . && docker run redis:and-use\n",
        "          docker run redis:and-use\n",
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
fn disabled_errexit_makes_later_uses_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          set +e\n",
        "          docker build -t redis:no-errexit .\n",
        "          docker run redis:no-errexit\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn failure_tolerant_steps_do_not_inherit_a_certain_build() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker build -t redis:conditional-consumer .\n",
        "      - if: always()\n",
        "        run: docker run redis:conditional-consumer\n",
        "      - if: success()\n",
        "        run: docker run redis:conditional-consumer\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn nested_shells_do_not_inherit_errexit() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          sh -c 'docker build -t redis:nested-no-errexit .; echo done'\n",
        "          docker run redis:nested-no-errexit\n",
        "          sh -ec 'docker build -t redis:nested-errexit .; echo done'\n",
        "          docker run redis:nested-errexit\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings[0]
        .message
        .contains("redis:nested-no-errexit"));
}

#[test]
fn exact_allowed_exemptions_apply_before_uncertain_local_handling() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          if [ -n \"$BUILD\" ]; then\n",
        "            docker build -t \"${{ matrix.approved }}\" .\n",
        "          fi\n",
        "          docker run \"${{ matrix.approved }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn exported_docker_target_writes_do_not_reuse_the_default_daemon_exemption() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker build -t redis:exported-target .\n",
        "      - run: echo 'DOCKER_HOST=tcp://remote:2375' >> \"$GITHUB_ENV\"\n",
        "      - run: docker run redis:exported-target\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:exported-target")
    );
}

#[test]
fn github_env_writes_invalidate_the_inherited_value_in_later_steps() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: echo 'IMAGE=redis:github-env' >> \"$GITHUB_ENV\"\n",
        "      - run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn multiline_github_env_writes_invalidate_the_inherited_value_in_later_steps() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: printf 'IMAGE<<EOF\\nredis:github-env\\nEOF\\n' >> \"$GITHUB_ENV\"\n",
        "      - run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn ssh_scripts_do_not_inherit_the_local_workflow_environment() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: ssh build-host 'docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn docker_context_use_invalidates_default_target_matches() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker context use builder\n",
        "          docker build -t redis:context-switch .\n",
        "          docker context use runner\n",
        "          docker run redis:context-switch\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:context-switch")
    );
}

#[test]
fn docker_context_use_in_an_earlier_step_invalidates_default_target_matches() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker context use builder\n",
        "      - run: docker build -t redis:context-step .\n",
        "      - run: docker run redis:context-step\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:context-step")
    );
}

#[test]
fn ssh_scripts_resolve_only_assignments_inside_the_remote_script() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: ssh build-host 'IMAGE=redis:ssh-assigned; docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:ssh-assigned")
    );
}

#[test]
fn double_quoted_nested_scripts_do_not_resolve_caller_expansions_in_the_child() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: redis:caller-expanded\njobs:\n  test:\n    steps:\n",
        "      - run: bash -c \"IMAGE=ghcr.io/acme/inner:1; docker run $IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn command_substitution_builds_do_not_prove_image_creation() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          output=$(docker build -t redis:substituted .; true)\n",
        "          docker run redis:substituted\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn single_quoted_nested_scripts_resolve_in_the_child_shell() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: bash -c 'IMAGE=ghcr.io/acme/inner:1; docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn backtick_builds_do_not_prove_image_creation() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          output=`docker build -t redis:backtick .; true`\n",
        "          docker run redis:backtick\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn docker_functions_make_shadowed_docker_invocations_unanalyzable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker() { printf '%s\\n' \"$*\"; }\n",
        "          docker run redis:shadowed\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("shell function named `docker`"));
}

#[test]
fn function_keyword_docker_definitions_are_shadows() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          function docker { printf '%s\\n' \"$*\"; }\n",
        "          docker run redis:shadowed-keyword\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn command_docker_bypasses_a_shell_function() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker() { printf '%s\\n' \"$*\"; }\n",
        "          command docker run redis:shadowed-command\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:shadowed-command")
    );
}

#[test]
fn an_explicit_docker_path_is_not_shadowed_by_a_shell_function() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker() { printf '%s\\n' \"$*\"; }\n",
        "          /usr/bin/docker run redis:shadowed-path\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:shadowed-path")
    );
}

#[test]
fn whole_step_alias_reports_the_alias_use_line() {
    let source = concat!(
        "x-step: &shared\n  run: docker pull redis:aliased-run\n",
        "jobs:\n  test:\n    steps:\n",
        "      - *shared\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 6);
}
