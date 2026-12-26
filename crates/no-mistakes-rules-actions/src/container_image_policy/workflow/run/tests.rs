mod builds;
mod stdin;
mod targets;

use super::{scan_document_runs, ScanInput};
use crate::container_image_policy::tests::compiled;
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};

fn scan(source: &str) -> AnalysisDiagnostics {
    scan_kind(source, false)
}

fn scan_kind(source: &str, action: bool) -> AnalysisDiagnostics {
    let (document, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document_runs(
        ScanInput {
            document: &document,
            source,
            rel: ".github/workflows/ci.yml",
            opts: &compiled(&["ghcr.io/acme/"], false),
            audit: AuditContext::new(Unanalyzable::Report, None, None),
        },
        0,
        action,
        &mut diagnostics,
    );
    diagnostics
}

fn workflow(script: &str) -> String {
    format!("on: push\njobs:\n  test:\n    steps:\n      - run: |\n{script}")
}

fn indented(script: &str) -> String {
    script
        .lines()
        .map(|line| format!("          {line}\n"))
        .collect()
}

#[test]
fn docker_run_pull_and_create_images_are_checked() {
    let source = workflow(&indented(
        "docker run ghcr.io/acme/runner:1\n\
         docker pull redis:7\n\
         docker create --name cache -v a:b redis:7\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("redis:7")));
    assert!(diagnostics.findings[0].message.contains("docker pull"));
    assert!(diagnostics.findings[1]
        .message
        .contains("docker run/create"));
}

#[test]
fn local_tags_and_uncertain_buildx_defaults_are_distinguished() {
    let source = workflow(&indented(
        "docker build -t local.test/app:1 .\n\
         docker run local.test/app:1\n\
         docker run --pull=always local.test/app:1\n\
         docker buildx build --load -t local.test/tool:2 .\n\
         docker create local.test/tool:2\n\
         docker buildx build -t local.test/pushed:3 .\n\
         docker run local.test/pushed:3\n\
         docker tag local.test/app:1 local.test/copy:1\n\
         docker run local.test/copy:1\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("local.test/app:1")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")
            && finding.message.contains("may be local only")));
}

#[test]
fn local_tags_do_not_cross_job_boundaries() {
    let source = concat!(
        "on: push\njobs:\n  build:\n    steps:\n",
        "      - run: docker build -t local.test/app:1 .\n",
        "  test:\n    steps:\n",
        "      - run: docker run local.test/app:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("local.test/app:1")
    );
}

#[test]
fn build_push_action_load_tags_are_local_but_pulls_are_not() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: local.test/action:1\n",
        "      - run: docker run local.test/action:1\n",
        "      - run: docker pull local.test/action:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("local.test/action:1")
    );
    assert!(diagnostics.findings[0].message.contains("docker pull"));
}

#[test]
fn literal_env_is_resolved_and_unknown_values_follow_unanalyzable() {
    let source = concat!(
        "env:\n  GLOBAL_IMAGE: redis:7\n",
        "on: push\njobs:\n  test:\n    env:\n      JOB_IMAGE: ghcr.io/acme/job:1\n      MATRIX_IMAGE: ${{ matrix.approved }}\n",
        "    steps:\n",
        "      - env:\n          STEP_IMAGE: ghcr.io/acme/step:1\n",
        "        run: |\n",
        "          docker run $STEP_IMAGE\n",
        "          docker run ${JOB_IMAGE}\n",
        "          docker run $GLOBAL_IMAGE\n",
        "          docker run $MATRIX_IMAGE\n",
        "          docker run $MISSING_IMAGE\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:7")));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable")
            && finding.message.contains("$MISSING_IMAGE")
    }));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable")
            && finding.message.contains("$MATRIX_IMAGE")
    }));
}

#[test]
fn expressions_echo_compose_and_unknown_options_behave_as_specified() {
    let source = workflow(&indented(
        "echo \"docker run redis:7\"\n\
         docker compose run redis:7\n\
         docker run '${{ matrix.approved }}' echo redis:7\n\
         docker run --mystery value redis:7\n\
         docker $SUBCOMMAND redis:7\n\
         docker --mystery=x run redis:7\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    let finding = &diagnostics.findings[0];
    assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
    assert!(finding.message.contains("--mystery"));
}

#[test]
fn nested_shell_commands_are_checked() {
    let source = workflow(&indented(
        "sh -c 'docker pull redis:7'\n\
         sudo -E docker pull registry.example.test/wrapped:1\n\
         if true; then docker run ghcr.io/acme/ok:1; fi\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
    assert_eq!(
        diagnostics.findings[1].target.as_deref(),
        Some("registry.example.test/wrapped:1")
    );
}

#[test]
fn composite_action_run_steps_are_checked() {
    let source = concat!(
        "runs:\n",
        "  using: composite\n",
        "  steps:\n",
        "    - run: docker pull redis:7\n",
    );
    let diagnostics = scan_kind(source, true);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 4);
}

#[test]
fn dynamic_job_env_overrides_remove_the_inherited_literal() {
    let source = concat!(
        "env:\n  IMAGE: ghcr.io/acme/inherited:1\n",
        "on: push\njobs:\n  test:\n    env:\n      IMAGE: ${{ matrix.image }}\n",
        "    steps:\n",
        "      - run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0].message.contains("$IMAGE"));
}

#[test]
fn literal_shell_assignments_replace_env_and_conditional_ones_invalidate_it() {
    let source = concat!(
        "env:\n  IMAGE: redis:7\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=ghcr.io/acme/assigned:1\n",
        "          docker run \"$IMAGE\"\n",
        "          export EXPORTED_IMAGE=ghcr.io/acme/exported:1\n",
        "          docker run \"$EXPORTED_IMAGE\"\n",
        "      - run: |\n",
        "          if true; then IMAGE=redis:7; fi\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:7")));
}

#[test]
fn built_tags_are_stored_by_their_resolved_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - env:\n          IMAGE: local.test/built:1\n",
        "        run: docker build -t \"$IMAGE\" .\n",
        "      - run: docker run local.test/built:1\n",
        "      - env:\n          IMAGE: redis:7\n",
        "        run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn multibyte_action_tag_text_does_not_panic() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n",
        "          load: true\n",
        "          tags: local.test/umläut:1\n",
        "      - run: docker run local.test/umläut:1\n",
    );
    let diagnostics = scan(source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn shell_expansions_are_resolved_before_option_boundaries() {
    let source = concat!(
        "env:\n  DOCKER_FLAGS: --rm\n  MULTI_FLAGS: --name cache\n  EMPTY_FLAGS: \"\"\n  GLOB_FLAGS: --r*\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker run $DOCKER_FLAGS ghcr.io/acme/runner:1\n",
        "          docker run \"$DOCKER_FLAGS\" redis:7\n",
        "          docker run $MULTI_FLAGS registry.example.test/boundary:1\n",
        "          docker run $EMPTY_FLAGS registry.example.test/empty:1\n",
        "          docker run $GLOB_FLAGS registry.example.test/glob:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:7")));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable")
            && finding.message.contains("$MULTI_FLAGS")
    }));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable")
            && finding.message.contains("$EMPTY_FLAGS")
    }));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable") && finding.message.contains("$GLOB_FLAGS")
    }));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("--rm")));
}

#[test]
fn append_assignments_invalidate_the_shell_value() {
    let source = workflow(&indented(
        "IMAGE=ghcr.io/acme/runner:1\n\
         IMAGE+=/appended\n\
         docker run \"$IMAGE\"\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0].message.contains("$IMAGE"));
}

#[test]
fn separate_long_build_tag_values_do_not_hide_load() {
    let source = workflow(&indented(
        "docker buildx build --tag local.test/app:1 --load .\n\
         docker run local.test/app:1\n",
    ));
    let diagnostics = scan(&source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn expression_assignments_keep_the_original_expression() {
    let source = workflow(&indented(
        "APPROVED='${{ matrix.approved }}'\n\
         docker run \"$APPROVED\"\n\
         IMAGE='${{ matrix.image }}'\n\
         docker run \"$IMAGE\"\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("${{ matrix.image }}"));
    assert!(!diagnostics.findings[0].message.contains("____"));
}

#[test]
fn nested_shell_assignments_apply_only_inside_their_script() {
    let source = workflow(&indented(
        "sh -c 'IMAGE=ghcr.io/acme/nested:1; docker run \"$IMAGE\"'\n\
         sh -c 'IMAGE=redis:7; docker run \"$IMAGE\"'\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
    assert!(!diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn outer_assignments_invalidate_inherited_env_inside_nested_shells() {
    let source = concat!(
        "env:\n  IMAGE: ghcr.io/acme/inherited:1\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=redis:7\n",
        "          sh -c 'docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0].message.contains("$IMAGE"));
}

#[test]
fn command_prefix_assignments_apply_to_nested_shells_without_persisting() {
    let source = concat!(
        "env:\n  IMAGE: redis:7\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          true && IMAGE=ghcr.io/acme/nested:1 sh -c 'docker run \"$IMAGE\"'\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn separate_pull_policy_values_are_resolved_before_local_exemptions() {
    let source = concat!(
        "env:\n  PULL: always\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:7 .\n",
        "          docker run --pull \"$PULL\" redis:7\n",
        "      - run: |\n",
        "          docker build -t redis:7 .\n",
        "          docker run --pull \"$MISSING_PULL\" redis:7\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:7")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn local_image_exemptions_do_not_cross_docker_contexts() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker --context builder build -t redis:7 .\n",
        "          docker --context runner run redis:7\n",
        "          docker --context builder run redis:7\n",
        "          docker build -t redis:8 .\n",
        "          DOCKER_CONTEXT=builder docker build -t redis:9 .\n",
        "          DOCKER_CONTEXT=runner docker run redis:9\n",
        "          DOCKER_CONTEXT=builder docker run redis:9\n",
        "      - env:\n          DOCKER_CONTEXT: runner\n",
        "        run: |\n",
        "          docker run redis:8\n",
        "          docker build -t redis:8 .\n",
        "          docker run redis:8\n",
        "      - env:\n          DOCKER_CONTEXT: ${{ matrix.context }}\n",
        "        run: |\n",
        "          docker build -t redis:10 .\n",
        "          docker run redis:10\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
    assert_eq!(diagnostics.findings[1].target.as_deref(), Some("redis:9"));
    assert_eq!(diagnostics.findings[2].target.as_deref(), Some("redis:8"));
    assert_eq!(diagnostics.findings[3].target.as_deref(), Some("redis:10"));
}

#[test]
fn local_image_matching_normalizes_the_implicit_latest_tag() {
    let source = workflow(&indented(
        "docker build -t local.test/implicit .\n\
         docker run local.test/implicit:latest\n\
         docker build -t local.test/explicit:latest .\n\
         docker run local.test/explicit\n",
    ));
    let diagnostics = scan(&source);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn array_literals_are_not_docker_commands_but_their_substitutions_are() {
    let source = workflow(&indented(
        "args=(docker pull redis:7)\n\
         more=(x $(docker pull redis:7))\n",
    ));
    let diagnostics = scan(&source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn flow_style_run_steps_report_their_yaml_line() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - { run: \"docker pull redis:7\" }\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 5);
}
