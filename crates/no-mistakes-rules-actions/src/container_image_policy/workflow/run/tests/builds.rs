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
