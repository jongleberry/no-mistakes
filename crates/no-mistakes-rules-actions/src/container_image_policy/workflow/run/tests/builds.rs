// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn docker_build_output_exporters_decide_local_image_writes() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --output type=docker -t redis:buildx-docker .\n",
        "          docker run redis:buildx-docker\n",
        "          docker build --output type=local,dest=out -t redis:local-files .\n",
        "          docker run redis:local-files\n",
        "          docker buildx build --output type=docker --output type=local,dest=out -t redis:multi .\n",
        "          docker run redis:multi\n",
        "          docker buildx build --output type=local,dest=out -t redis:buildx-local .\n",
        "          docker run redis:buildx-local\n",
        "          docker buildx build -o type=docker -t redis:short-docker .\n",
        "          docker run redis:short-docker\n",
        "          docker buildx build -otype=local,dest=out -t redis:short-local .\n",
        "          docker run redis:short-local\n",
        "          docker buildx build --output 'type=local,dest=\"out,dir\"' -t redis:quoted-local .\n",
        "          docker run redis:quoted-local\n",
        "          docker buildx build --output type=docker,dest=out.tar -t redis:docker-file .\n",
        "          docker run redis:docker-file\n",
        "          docker buildx build --output type=mystery -t redis:mystery-exporter .\n",
        "          docker run redis:mystery-exporter\n",
        "          docker buildx build --output dest=out -t redis:missing-type .\n",
        "          docker run redis:missing-type\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 7, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:local-files")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:buildx-local")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:short-local")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:quoted-local")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:docker-file")));
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
            .count(),
        2
    );
}

#[test]
fn buildx_boolean_load_values_and_push_follow_the_effective_exporter() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --load=1 -t redis:load-one .\n",
        "          docker run redis:load-one\n",
        "          docker buildx build --load=false -t redis:load-false .\n",
        "          docker run redis:load-false\n",
        "          docker buildx build --load=0 -t redis:load-zero .\n",
        "          docker run redis:load-zero\n",
        "          docker buildx build --push -t redis:push-only .\n",
        "          docker run redis:push-only\n",
        "          docker build --push=false -t redis:push-false .\n",
        "          docker run redis:push-false\n",
        "          docker buildx build --load=${{ matrix.load }} -t redis:load-expression .\n",
        "          docker run redis:load-expression\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:push-only")));
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
            .count(),
        3
    );
}

#[test]
fn unreadable_build_output_exporters_make_later_uses_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --output \"$MISSING_BUILDX_EXPORTER\" -t redis:buildx-output .\n",
        "          docker run redis:buildx-output\n",
        "          docker build --output \"${{ matrix.exporter }}\" -t redis:build-output .\n",
        "          docker run redis:build-output\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn build_option_value_forms_are_scanned_before_local_tags() {
    let source = concat!(
        "env:\n  OUTPUT_TYPE: type=local,dest=out\n  OUTPUT_WORDS: type=local dest=out\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build --tag=redis:inline-long --quiet .\n",
        "          docker run redis:inline-long\n",
        "          docker build -q -tredis:inline-short .\n",
        "          docker run redis:inline-short\n",
        "          docker buildx build --output \"$OUTPUT_TYPE\" -t redis:resolved-output .\n",
        "          docker run redis:resolved-output\n",
        "          docker buildx build --output=type=local,dest=out -t redis:inline-output .\n",
        "          docker run redis:inline-output\n",
        "          docker buildx build --output $OUTPUT_WORDS -t redis:split-output .\n",
        "          docker run redis:split-output\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:resolved-output")
    );
    assert_eq!(
        diagnostics.findings[1].target.as_deref(),
        Some("redis:inline-output")
    );
    assert_eq!(
        diagnostics.findings[2].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn progress_and_unknown_options_do_not_hide_build_output_semantics() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:progress-scan --progress plain --output type=local,dest=out .\n",
        "          docker run redis:progress-scan\n",
        "          docker build -t redis:double-dash-scan -- .\n",
        "          docker run redis:double-dash-scan\n",
        "          docker build -t redis:unknown-scan --mystery value .\n",
        "          docker run redis:unknown-scan\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:progress-scan")
    );
    assert_eq!(
        diagnostics.findings[1].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn check_only_builds_do_not_write_local_images() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build --check -t redis:checked .\n",
        "          docker run redis:checked\n",
        "          docker buildx build --call=check -t redis:inline-check .\n",
        "          docker run redis:inline-check\n",
        "          docker buildx build --call check -t redis:separate-check .\n",
        "          docker run redis:separate-check\n",
        "          docker buildx build --call=build --check -t redis:build-then-check .\n",
        "          docker run redis:build-then-check\n",
        "          docker build --check=false -t redis:check-false .\n",
        "          docker run redis:check-false\n",
        "          docker build --check --call=build -t redis:check-then-build .\n",
        "          docker run redis:check-then-build\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 4, "{:?}", diagnostics.findings);
    for image in [
        "redis:checked",
        "redis:inline-check",
        "redis:separate-check",
        "redis:build-then-check",
    ] {
        assert!(
            diagnostics
                .findings
                .iter()
                .any(|finding| finding.target.as_deref() == Some(image)),
            "{image}: {:?}",
            diagnostics.findings
        );
    }
}

#[test]
fn parallel_steps_are_checked_without_sharing_sibling_builds() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - run: docker pull redis:parallel-pull\n",
        "          - run: docker build -t local.test/parallel:1 .\n",
        "          - run: docker run local.test/parallel:1\n",
        "      - run: docker run local.test/parallel:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("redis:parallel-pull") && finding.line == 6
    }));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable")
            && finding.line == 8
            && finding.message.contains("local.test/parallel:1")
    }));
}

#[test]
fn parallel_action_builds_merge_after_the_group() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - uses: docker/build-push-action@v6\n",
        "            with:\n",
        "              load: true\n",
        "              tags: local.test/parallel-action:1\n",
        "          - run: docker run local.test/parallel-action:1\n",
        "      - run: docker run local.test/parallel-action:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("local.test/parallel-action:1"));
    assert_eq!(diagnostics.findings[0].line, 10);
}

#[test]
fn parallel_steps_keep_their_step_environment() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - env:\n              IMAGE: redis:parallel-env\n",
        "            run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:parallel-env")
    );
    assert_eq!(diagnostics.findings[0].line, 8);
}

#[test]
fn conditional_parallel_groups_do_not_exempt_later_uses() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - if: ${{ matrix.experimental }}\n",
        "        parallel:\n",
        "          - run: docker build -t redis:parallel-conditional .\n",
        "      - run: docker run redis:parallel-conditional\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn nested_conditional_parallel_groups_do_not_exempt_later_uses() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - if: ${{ matrix.experimental }}\n",
        "            parallel:\n",
        "              - run: docker build -t redis:nested-parallel-conditional .\n",
        "      - run: docker run redis:nested-parallel-conditional\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn parallel_multiline_run_steps_report_their_yaml_line() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - run: |\n",
        "              echo start\n",
        "              docker pull redis:parallel-lines\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 8);
}

#[test]
fn nested_parallel_groups_do_not_share_outer_sibling_builds() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - run: docker build -t local.test/nested-parallel:1 .\n",
        "          - parallel:\n",
        "              - run: docker run local.test/nested-parallel:1\n",
        "      - run: docker run local.test/nested-parallel:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0]
        .message
        .contains("local.test/nested-parallel:1"));
    assert_eq!(diagnostics.findings[0].line, 8);
}

#[test]
fn parallel_step_builds_do_not_uncertainly_precede_earlier_uses_in_the_same_step() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - run: |\n",
        "              docker run local.test/before-own-build:1\n",
        "              docker build -t local.test/before-own-build:1 .\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("local.test/before-own-build:1")
    );
}

#[test]
fn parallel_run_step_alias_traversal_is_bounded() {
    use std::fmt::Write;

    let mut source = String::from("x-step-0: &step0\n  - run: echo ok\n");
    for depth in 1..=257 {
        writeln!(
            source,
            "x-step-{depth}: &step{depth}\n  - parallel: *step{}",
            depth - 1
        )
        .unwrap();
    }
    source.push_str("on: push\njobs:\n  test:\n    steps:\n      - parallel: *step257\n");
    let diagnostics = scan(&source);
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable")
            && finding
                .message
                .contains("run-step traversal exceeded its budget")
    }));
}

mod edge;
mod split;

#[test]
fn action_tag_env_expressions_resolve_in_their_own_step_context() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        env:\n          IMAGE: local.test/action-env:1\n",
        "        with:\n          load: true\n          tags: ${{ env.IMAGE }}\n",
        "      - env:\n          IMAGE: redis:action-env-conflict\n",
        "        run: docker run \"${{ env.IMAGE }}\"\n",
        "      - env:\n          IMAGE: local.test/action-env:1\n",
        "        run: docker run \"${{ env.IMAGE }}\"\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n          load: true\n          tags: ${{ matrix.image }}\n",
        "      - run: docker run \"${{ matrix.image }}\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert!(diagnostics.findings[0].message.contains("${{ env.IMAGE }}"));
}

#[test]
fn tolerated_build_failures_make_later_uses_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker build -t redis:tolerated-build .\n",
        "        continue-on-error: true\n",
        "      - run: docker run redis:tolerated-build\n",
        "      - uses: docker/build-push-action@v6\n",
        "        continue-on-error: true\n",
        "        with:\n          load: true\n          tags: redis:tolerated-action\n",
        "      - run: docker run redis:tolerated-action\n",
        "      - run: |\n",
        "          docker build -t redis:tolerated-shell . || true\n",
        "          docker run redis:tolerated-shell\n",
        "      - run: sh -c 'docker build -t redis:tolerated-nested .' || true\n",
        "      - run: docker run redis:tolerated-nested\n",
        "      - run: \"! docker build -t redis:tolerated-negated .\"\n",
        "      - run: docker run redis:tolerated-negated\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 5, "{:?}", diagnostics.findings);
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
fn parallel_removals_keep_the_final_image_presence_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - parallel:\n",
        "          - run: docker build -t redis:parallel-removal .\n",
        "          - run: docker image rm redis:parallel-removal\n",
        "      - run: docker run redis:parallel-removal\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn printf_v_writes_do_not_leave_stale_inherited_images() {
    let source = concat!(
        "env:\n  IMAGE: ghcr.io/acme/inherited:1\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          printf -v IMAGE '%s' redis:printf-separate\n",
        "          docker run \"$IMAGE\"\n",
        "          printf -vIMAGE '%s' redis:printf-attached\n",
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
fn container_exec_scripts_use_only_readable_container_env_overrides() {
    let source = concat!(
        "env:\n  IMAGE: ghcr.io/acme/inherited:1\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker exec -e IMAGE=redis:container-env builder sh -c 'docker run \"$IMAGE\"'\n",
        "          docker exec builder sh -c 'docker run \"$IMAGE\"'\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:container-env")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
}
