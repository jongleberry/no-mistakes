// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests/builds.rs
use super::super::scan;

#[test]
fn empty_assignments_replace_inherited_values_and_reach_child_shells() {
    let source = concat!(
        "env:\n  PREFIX: ghcr.io/acme/\n  CHILD_PREFIX: ghcr.io/acme/\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          PREFIX=\n",
        "          docker run \"${PREFIX}redis:7\"\n",
        "          CHILD_PREFIX= bash -c 'docker run \"${CHILD_PREFIX}alpine:3\"'\n",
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
        .any(|finding| finding.target.as_deref() == Some("alpine:3")));
}

#[test]
fn background_assignments_do_not_update_the_calling_shell() {
    let source = concat!(
        "env:\n  IMAGE: redis:7\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          IMAGE=ghcr.io/acme/runner:1 & wait\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn removed_tags_no_longer_exempt_later_uses() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:7 .\n",
        "          docker image rm redis:7\n",
        "          docker run redis:7\n",
        "          docker build -t redis:8 .\n",
        "          if [ \"$REMOVE\" = yes ]; then docker image rm redis:8; fi\n",
        "          docker run redis:8\n",
        "          docker build -t redis:10 .\n",
        "          docker rmi redis:10\n",
        "          docker run redis:10\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:7")));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable") && finding.message.contains("redis:8")
    }));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:10")));
}

#[test]
fn ssh_builds_do_not_exempt_local_uses() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          ssh build-host 'docker build -t redis:9 .'\n",
        "          ssh build-host 'docker run redis:remote-use'\n",
        "          ssh build-host 'docker --context remote build -t redis:ssh-context .'\n",
        "          docker --context remote run redis:ssh-context\n",
        "          docker run redis:9\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 3, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:9")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:remote-use")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:ssh-context")));
}

#[test]
fn removal_option_forms_are_scanned_or_reported() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:11 .\n",
        "          docker image rm --force redis:11\n",
        "          docker run redis:11\n",
        "          docker image rm --force=false --no-prune redis:12\n",
        "          docker image rm -- redis:13\n",
        "          docker image rm --help redis:14\n",
        "          docker image rm --unknown redis:15\n",
        "          docker image rm -q redis:16\n",
        "          docker image rm\n",
    );
    let diagnostics = scan(source);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:11")));
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
            .count(),
        2,
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn interspersed_removal_options_do_not_hide_later_operands() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:22 -t redis:23 .\n",
        "          docker rmi redis:22 -f redis:23\n",
        "          docker run redis:22\n",
        "          docker run redis:23\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:22")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:23")));
}

#[test]
fn unreadable_removals_make_local_presence_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:20 .\n",
        "          docker image rm \"$UNKNOWN_REMOVAL\"\n",
        "          docker run redis:20\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.message.contains("may be local only") && finding.message.contains("redis:20")
    }));
}

#[test]
fn parallel_removals_make_sibling_and_later_uses_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker build -t local.test/premove:1 .\n",
        "      - parallel:\n",
        "          - run: docker image rm local.test/premove:1\n",
        "          - run: docker run local.test/premove:1\n",
        "      - run: docker run local.test/premove:1\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn conditional_step_removals_apply_inside_their_step_only() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: docker build -t redis:21 .\n",
        "      - if: ${{ github.event_name == 'push' }}\n",
        "        run: |\n",
        "          docker image rm redis:21\n",
        "          docker run redis:21\n",
        "      - run: docker run redis:21\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:21")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn unset_removes_inherited_values_before_later_expansion() {
    let source = concat!(
        "env:\n  PREFIX: ghcr.io/acme/\n  FUNCTION_PREFIX: ghcr.io/acme/\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          unset PREFIX\n",
        "          docker run \"${PREFIX}redis:7\"\n",
        "          unset -f FUNCTION_PREFIX\n",
        "          docker run \"${FUNCTION_PREFIX}alpine:3\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn eval_unset_reaches_the_calling_shell() {
    let source = concat!(
        "env:\n  PREFIX: ghcr.io/acme/\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          eval 'unset PREFIX'\n",
        "          docker run \"${PREFIX}redis:7\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn trap_builds_do_not_exempt_uses_before_the_handler_runs() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          trap 'docker build -t redis:7 .' EXIT\n",
        "          docker run redis:7\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn dynamic_and_unusual_unsets_invalidate_conservatively() {
    for command in [
        "unset \"$DYNAMIC\"",
        "unset -Z PREFIX",
        "unset -v -- PREFIX",
        "unset bad-name",
    ] {
        let source = format!(
            concat!(
                "env:\n  PREFIX: ghcr.io/acme/\n",
                "on: push\njobs:\n  test:\n    steps:\n",
                "      - run: |\n",
                "          {}\n",
                "          docker run \"${{PREFIX}}redis:7\"\n",
            ),
            command
        );
        let diagnostics = scan(&source);
        assert_eq!(
            diagnostics.findings.len(),
            1,
            "{command}: {:?}",
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.findings[0].target.as_deref(),
            Some("unanalyzable"),
            "{command}"
        );
    }
}

#[test]
fn background_builds_do_not_exempt_uses_before_completion() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:7 . & docker run redis:7\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn read_replaces_inherited_values_before_later_expansion() {
    let source = concat!(
        "env:\n  IMAGE: ghcr.io/acme/runner:1\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          read -r IMAGE <<< redis:7\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn read_option_and_destination_forms_invalidate_conservatively() {
    let source = concat!(
        "env:\n",
        "  IMAGE: ghcr.io/acme/runner:1\n",
        "  REPLY: ghcr.io/acme/runner:1\n",
        "  IMAGES: ghcr.io/acme/runner:1\n",
        "  INLINE: ghcr.io/acme/runner:1\n",
        "  IMAGE2: ghcr.io/acme/runner:1\n",
        "  IMAGE3: ghcr.io/acme/runner:1\n",
        "  MAPS: ghcr.io/acme/runner:1\n",
        "  MAPFILE: ghcr.io/acme/runner:1\n",
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          read -r IMAGE <<< redis:7\n",
        "          docker run \"$IMAGE\"\n",
        "          read <<< redis:7\n",
        "          docker run \"$REPLY\"\n",
        "          read -a IMAGES <<< redis:7\n",
        "          docker run \"$IMAGES\"\n",
        "          read -aINLINE <<< redis:7\n",
        "          docker run \"$INLINE\"\n",
        "          read -- IMAGE2 <<< redis:7\n",
        "          docker run \"$IMAGE2\"\n",
        "          read -p prompt -t 1 -n 1 IMAGE3 <<< redis:7\n",
        "          docker run \"$IMAGE3\"\n",
        "          mapfile MAPS <<< redis:7\n",
        "          docker run \"$MAPS\"\n",
        "          mapfile -n 1 <<< redis:7\n",
        "          docker run \"$MAPFILE\"\n",
        "      - run: |\n",
        "          read 'IMAGES[0]' <<< redis:7\n",
        "          docker run \"$IMAGES\"\n",
        "      - run: |\n",
        "          read \"$DYNAMIC\" <<< redis:7\n",
        "          docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 10, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
    for name in [
        "$IMAGE", "$REPLY", "$IMAGES", "$INLINE", "$IMAGE2", "$IMAGE3", "$MAPS", "$MAPFILE",
    ] {
        assert!(
            diagnostics
                .findings
                .iter()
                .any(|finding| finding.message.contains(name)),
            "{name}: {:?}",
            diagnostics.findings
        );
    }
}

#[test]
fn container_exec_builds_do_not_exempt_host_uses() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker exec builder sh -c 'docker build -t redis:23 .'\n",
        "          docker run redis:23\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:23"));
}

#[test]
fn docker_global_options_do_not_hide_container_exec_boundaries() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker --context remote exec builder sh -c 'docker build -t redis:24 .'\n",
        "          docker run redis:24\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:24"));
}

#[test]
fn splitting_removal_values_remove_each_image() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker build -t redis:split-remove-a .\n",
        "          docker build -t redis:split-remove-b .\n",
        "          IMAGES='redis:split-remove-a redis:split-remove-b'\n",
        "          docker image rm $IMAGES\n",
        "          docker run redis:split-remove-a\n",
        "          docker run redis:split-remove-b\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:split-remove-a")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.target.as_deref() == Some("redis:split-remove-b")));
}

#[test]
fn unresolved_call_methods_keep_loaded_builds_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          docker buildx build --load --call=${{ inputs.method }} -t redis:dynamic-call .\n",
        "          docker run redis:dynamic-call\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn unreadable_action_output_modes_make_later_uses_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n          load: ${{ github.event_name == 'pull_request' }}\n          tags: redis:action-load-expression\n",
        "      - run: docker run redis:action-load-expression\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n          outputs: ${{ matrix.outputs }}\n          tags: redis:action-outputs-expression\n",
        "      - run: docker run redis:action-outputs-expression\n",
        "      - uses: docker/build-push-action@v6\n",
        "        with:\n          outputs: type=docker\n          tags: redis:action-docker-output\n",
        "      - run: docker run redis:action-docker-output\n",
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
        .any(|finding| finding.message.contains("redis:action-load-expression")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("redis:action-outputs-expression")));
}
