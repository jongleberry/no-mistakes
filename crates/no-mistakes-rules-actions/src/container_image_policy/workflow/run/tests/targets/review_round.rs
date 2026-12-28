// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn the_last_pipefail_write_in_one_set_invocation_applies() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set -o pipefail +o pipefail\n",
        "          docker build -t redis:last-pipefail-write . | true\n",
        "          docker run redis:last-pipefail-write\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn a_sourced_script_return_makes_its_later_build_unreachable() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          source /dev/stdin <<< 'return 0; docker build -t redis:after-sourced-return .'\n",
        "      - run: docker run redis:after-sourced-return\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:after-sourced-return")
    );
}

#[test]
fn echo_escape_writes_invalidate_the_inherited_value_in_later_steps() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: echo -e 'UNRELATED=1\\nIMAGE=redis:github-env' >> \"$GITHUB_ENV\"\n",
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
fn a_missing_pipefail_option_name_only_queries_the_settings() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set -o pipefail\n",
        "          set -o\n",
        "          docker build -t redis:pipefail-query . | true\n",
        "          docker run redis:pipefail-query\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn unreadable_pipefail_writes_remove_the_pipeline_proof() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set -o pipefail\n",
        "          set -o \"$PIPEFAIL_OPTION\"\n",
        "          docker build -t redis:dynamic-pipefail-value . | true\n",
        "          set -o pipefail\n",
        "          set \"$SET_OPTIONS\"\n",
        "          docker build -t redis:dynamic-pipefail-word . | true\n",
        "          docker run redis:dynamic-pipefail-value\n",
        "          docker run redis:dynamic-pipefail-word\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn a_conditional_sourced_return_makes_its_later_build_uncertain() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          source /dev/stdin <<< '[ -n \"$SKIP_BUILD\" ] && return 0; docker build -t redis:conditional-sourced-return .'\n",
        "      - run: docker run redis:conditional-sourced-return\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}

#[test]
fn a_return_inside_a_subshell_does_not_end_the_sourced_script() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - run: |\n",
        "          source /dev/stdin <<< '(return 0); docker build -t redis:after-subshell-return .'\n",
        "      - run: docker run redis:after-subshell-return\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
}

#[test]
fn dynamic_echo_output_invalidates_the_inherited_value_in_later_steps() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: echo -e \"$UNKNOWN_LINE\" >> \"$GITHUB_ENV\"\n",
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
fn unreadable_echo_escapes_invalidate_the_inherited_value_in_later_steps() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: ghcr.io/acme/inherited:1\njobs:\n  test:\n    steps:\n",
        "      - run: echo -e 'IMAGE=redis:\\x37' >> \"$GITHUB_ENV\"\n",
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
fn suppressed_echo_output_does_not_invalidate_the_inherited_value() {
    let source = concat!(
        "on: push\nenv:\n  IMAGE: redis:inherited\njobs:\n  test:\n    steps:\n",
        "      - run: echo -n >> \"$GITHUB_ENV\"\n",
        "      - run: docker run \"$IMAGE\"\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("redis:inherited")
    );
}

#[test]
fn pipefail_options_after_positional_arguments_do_not_apply() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set +o pipefail\n",
        "          set operand -o pipefail\n",
        "          docker build -t redis:pipefail-after-operand . | true\n",
        "          set - -o pipefail\n",
        "          docker build -t redis:pipefail-after-dash . | true\n",
        "          docker run redis:pipefail-after-operand\n",
        "          docker run redis:pipefail-after-dash\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn pipefail_option_clusters_apply_wherever_o_appears() {
    let source = concat!(
        "on: push\njobs:\n  test:\n    steps:\n",
        "      - shell: bash\n",
        "        run: |\n",
        "          set +o pipefail\n",
        "          set -eou pipefail\n",
        "          docker build -t redis:pipefail-cluster-enable . | true\n",
        "          set +eou pipefail\n",
        "          docker build -t redis:pipefail-cluster-disable . | true\n",
        "          docker run redis:pipefail-cluster-enable\n",
        "          docker run redis:pipefail-cluster-disable\n",
    );
    let diagnostics = scan(source);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("unanalyzable")
    );
}
