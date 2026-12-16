use super::*;
use tests::*;
#[test]
fn dockerfile_parsing_handles_args_expansions_multistage_copy_onbuild_and_errors() {
    let mut primary = ArgScope::default();
    primary.insert("EMPTY".into(), ArgValue::Known(String::new()));
    primary.insert("SET".into(), ArgValue::Known("v1".into()));
    let mut fallback = ArgScope::default();
    fallback.insert("GLOBAL".into(), ArgValue::Known("g1".into()));
    assert_eq!(eval_var_expr("EMPTY:-def", &primary, None).unwrap(), "def");
    assert_eq!(eval_var_expr("SET:-def", &primary, None).unwrap(), "v1");
    assert_eq!(eval_var_expr("EMPTY-def", &primary, None).unwrap(), "");
    assert_eq!(eval_var_expr("MISSING-def", &primary, None).unwrap(), "def");
    assert_eq!(eval_var_expr("SET:+alt", &primary, None).unwrap(), "alt");
    assert_eq!(eval_var_expr("EMPTY:+alt", &primary, None).unwrap(), "");
    assert_eq!(eval_var_expr("EMPTY+alt", &primary, None).unwrap(), "alt");
    assert_eq!(eval_var_expr("MISSING+alt", &primary, None).unwrap(), "");
    assert_eq!(
        eval_var_expr("GLOBAL", &primary, Some(&fallback)).unwrap(),
        "g1"
    );
    assert!(eval_var_expr("MISSING", &primary, None).is_err());
    assert_eq!(
        expand_param_value("plain", &primary, None).unwrap(),
        "plain"
    );
    assert_eq!(
        expand_param_value("$SET/x", &primary, None).unwrap(),
        "v1/x"
    );
    assert_eq!(
        expand_param_value("${SET}/x", &primary, None).unwrap(),
        "v1/x"
    );
    assert_eq!(
        expand_param_value("$-lit", &primary, None).unwrap(),
        "$-lit"
    );
    assert!(expand_param_value("${UNCLOSED", &primary, None).is_err());

    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let source = format!(
        concat!(
            "ARG REG=\"ghcr.io/acme\"\n",
            "ARG TAG='22'\n",
            "ARG EMPTY_ARG\n",
            "ARG TOOL=${{REG}}/tool:${{TAG}}@sha256:{digest}\n",
            "FROM ${{REG}}/node:${{EMPTY_ARG:-22}}@sha256:{digest} AS Builder\n",
            "ARG TOOL\n",
            "ARG STAGE_UNSET\n",
            "COPY --from=$TOOL /bin/tool /bin/tool\n",
            "COPY --from=$STAGE_UNSET /bin/x /bin/x\n",
            "ONBUILD COPY --from=ubuntu:24.04 /bin/y /bin/y\n",
            "FROM SCRATCH\n",
            "COPY --from=builder /app /app\n",
            "COPY --from=0 /out /out"
        ),
        digest = DIGEST
    );
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &opts,
        Unanalyzable::Advise,
        &mut diag,
    );
    assert_eq!(
        diag.advisories.len(),
        2,
        "expected variable COPY advisory; findings={:?}, advisories={:?}",
        diag.findings,
        diag.advisories
    );
    assert_eq!(
        diag.findings.len(),
        2,
        "expected ONBUILD ubuntu:24.04 registry + digest findings: {:?}",
        diag.findings
    );
    assert!(diag.findings.iter().all(|f| f.line == 10));

    let mut syntax_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.broken",
        "FROM\nRUN echo ok\n",
        &opts,
        Unanalyzable::Advise,
        &mut syntax_diag,
    );
    assert_eq!(syntax_diag.advisories.len(), 1);
    assert_eq!(syntax_diag.advisories[0].line, 1);
}
