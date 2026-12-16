use super::*;
use tests::*;
#[test]
fn dockerfile_handles_operator_in_word_quoted_from_forward_stage_and_arg_budget() {
    let mut scope = ArgScope::default();
    scope.insert("ENABLED".into(), ArgValue::Known("1".into()));
    assert_eq!(
        eval_var_expr("ENABLED+ghcr.io/acme/build-tool", &scope, None).unwrap(),
        "ghcr.io/acme/build-tool"
    );
    assert_eq!(
        expand_param_value("\"ghcr.io/acme/tool:1\"", &scope, None).unwrap(),
        "ghcr.io/acme/tool:1"
    );
    assert_eq!(
        expand_param_value("'ghcr.io/acme/tool:1'", &scope, None).unwrap(),
        "ghcr.io/acme/tool:1"
    );

    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let source = format!(
        concat!(
            "FROM scratch AS first\n",
            "COPY --from=later_stage /out /out\n",
            "COPY --from=\"ghcr.io/acme/tool:1@sha256:{d}\" /bin/t /bin/t\n",
            "COPY --from='ubuntu:24.04' /bin/u /bin/u\n",
            "FROM ghcr.io/acme/base:1@sha256:{d} AS later_stage\n",
        ),
        d = DIGEST
    );
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &opts,
        Unanalyzable::Advise,
        &mut diag,
    );
    assert!(diag.advisories.is_empty(), "{:?}", diag.advisories);
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);
    assert!(diag.findings.iter().all(|f| f.line == 4));

    let mut bomb = String::from("ARG A=");
    bomb.push_str(&"x".repeat(1024));
    bomb.push('\n');
    for i in 0..10 {
        let prev = if i == 0 {
            "A".to_owned()
        } else {
            format!("V{}", i - 1)
        };
        bomb.push_str(&format!("ARG V{i}=${prev}${prev}\n"));
    }
    bomb.push_str("FROM ghcr.io/acme/app:1\n");
    let mut bomb_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.bomb",
        &bomb,
        &opts,
        Unanalyzable::Advise,
        &mut bomb_diag,
    );
    assert_eq!(bomb_diag.advisories.len(), 1, "{:?}", bomb_diag.advisories);
    assert!(bomb_diag.advisories[0].message.contains("size budget"));
}

#[test]
fn onbuild_parent_alias_global_arg_redecl_and_workflow_normalization() {
    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let df = format!(
        concat!(
            "ARG REG=docker.io\n",
            "ARG REG\n",
            "FROM $REG/library/alpine:3.22\n",
            "FROM ghcr.io/acme/base:1@sha256:{d} AS ubuntu\n",
            "ONBUILD COPY --from=ubuntu /bin/sh /sh\n",
        ),
        d = DIGEST
    );
    scan_dockerfile_source("Dockerfile", &df, &opts, Unanalyzable::Advise, &mut diag);
    assert_eq!(diag.advisories.len(), 1, "{:?}", diag.advisories);
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);
    assert_eq!(diag.findings.iter().filter(|f| f.line == 3).count(), 2);
    assert_eq!(diag.advisories[0].line, 5);

    let wf = format!(
        concat!(
            "x-steps: &shared\n",
            "  - uses: docker://ubuntu:24.04\n",
            "jobs:\n",
            "  a:\n",
            "    container: docker://ghcr.io/acme/ci:1@sha256:{d}\n",
            "    services:\n",
            "      db:\n",
            "        image: docker://ghcr.io/acme/pg:16@sha256:{d}\n",
            "      disabled:\n",
            "        image: \"\"\n",
            "    steps: *shared\n",
        ),
        d = DIGEST
    );
    let (doc, _) = crate::yaml_document::Document::parse_with_comments(&wf);
    let mut wf_diag = AnalysisDiagnostics::default();
    super::workflow::test_support::scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &opts,
        Unanalyzable::Advise,
        &mut wf_diag,
        None,
    );
    assert!(wf_diag.advisories.is_empty(), "{:?}", wf_diag.advisories);
    assert_eq!(wf_diag.findings.len(), 2, "{:?}", wf_diag.findings);
    assert!(
        wf_diag.findings.iter().all(|f| f.line == 11),
        "aliased steps sequence must report on alias line 11: {:?}",
        wf_diag.findings
    );

    let huge = format!("docker://evil.io/{}:1", "a".repeat(600_000));
    let overflow_wf = format!("x-img: &big {huge}\njobs:\n  j:\n    container: *big\n");
    let (ov_doc, _) = crate::yaml_document::Document::parse_with_comments(&overflow_wf);
    let mut ov_diag = AnalysisDiagnostics::default();
    super::workflow::test_support::scan_document(
        &ov_doc,
        0,
        ".github/workflows/overflow.yml",
        &opts,
        Unanalyzable::Advise,
        &mut ov_diag,
        None,
    );
    assert_eq!(ov_diag.findings.len(), 1, "{:?}", ov_diag.findings);
    assert_eq!(ov_diag.findings[0].line, 4);
    assert!(ov_diag.findings[0]
        .message
        .contains("exceeded their byte budget"));
    assert!(ov_diag.advisories.is_empty(), "{:?}", ov_diag.advisories);
}
