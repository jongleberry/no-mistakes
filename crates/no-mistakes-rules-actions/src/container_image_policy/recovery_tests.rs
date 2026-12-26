use super::*;
use tests::*;
#[test]
fn workflow_recovery_and_missing_sources() {
    let opts = compiled(&["ghcr.io/acme/"], true);
    let pinned_root = crate::rules::tests::rule_fixture_root("github-actions-pinned-hash");
    let malformed = pinned_root.join("malformed/.github/workflows/malformed.yml");
    let many_comments = pinned_root.join("cases/many-comments/.github/workflows/ci.yml");
    let buffered_clean = pinned_root.join("cases/buffered-comments-clean/.github/workflows/ci.yml");
    let missing_wf = pinned_root.join("missing/.github/workflows/nope.yml");
    let missing_dockerfile = pinned_root.join("missing/Dockerfile");
    let sources = crate::rules::tests::TestActionsHost::new(&pinned_root, &Default::default());
    for (p, r) in [
        (&malformed, ".github/workflows/malformed.yml"),
        (&many_comments, ".github/workflows/ci.yml"),
        (&missing_wf, ".github/workflows/nope.yml"),
    ] {
        let d = super::workflow::test_support::scan_workflow_file(
            &pinned_root,
            p,
            r,
            &sources,
            &opts,
            Unanalyzable::Advise,
        );
        assert!(!d.advisories.is_empty(), "expected advisory for {r}");
    }
    let clean_buffered = super::workflow::test_support::scan_workflow_file(
        &pinned_root,
        &buffered_clean,
        ".github/workflows/ci.yml",
        &sources,
        &opts,
        Unanalyzable::Advise,
    );
    assert!(
        clean_buffered.findings.is_empty() && clean_buffered.advisories.is_empty(),
        "{:?} {:?}",
        clean_buffered.findings,
        clean_buffered.advisories
    );
    let df_d = super::dockerfile::test_support::scan_dockerfile(
        &pinned_root,
        &missing_dockerfile,
        "Dockerfile",
        &sources,
        &opts,
        Unanalyzable::Advise,
    );
    assert_eq!(df_d.advisories.len(), 1);
    let clean_wf = format!("x-img: &ok \"ghcr.io/acme/ci:1@sha256:{DIGEST}   \"\njobs:\n  a:\n    container: *ok\n  b:\n    container: *ok\n  c:\n    container: \"\"\n  d:\n    container:\n      image: \"docker://\"\n");
    let (cdoc, _) = crate::yaml_document::Document::parse_with_comments(&clean_wf);
    let mut cdiag = AnalysisDiagnostics::default();
    super::workflow::test_support::scan_document(
        &cdoc,
        0,
        ".github/workflows/clean.yml",
        &opts,
        Unanalyzable::Advise,
        &mut cdiag,
        None,
    );
    assert!(
        cdiag.findings.is_empty() && cdiag.advisories.is_empty(),
        "{:?} {:?}",
        cdiag.findings,
        cdiag.advisories
    );
    let edge_wf = "x-e: &e ${{ matrix.unlisted }}\njobs:\n  a:\n    services: ${{ matrix.svcs }}\n  b:\n    services:\n      cache: redis:7\n  c:\n    container: *e\n  d:\n    container: *e\n  e:\n    container: 123\n  f:\n    container:\n      image: true\n  g:\n    container: null\n";
    let (edoc, _) = crate::yaml_document::Document::parse_with_comments(edge_wf);
    let mut ediag = AnalysisDiagnostics::default();
    super::workflow::test_support::scan_document(
        &edoc,
        0,
        ".github/workflows/edge.yml",
        &opts,
        Unanalyzable::Advise,
        &mut ediag,
        None,
    );
    assert_eq!(
        ediag
            .findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [7, 7, 16, 16]
    );
    assert_eq!(ediag.advisories.len(), 4, "{:?}", ediag.advisories);
    let mut idiag = AnalysisDiagnostics::default();
    super::workflow::test_support::scan_document(
        &edoc,
        0,
        ".github/workflows/edge.yml",
        &opts,
        Unanalyzable::Ignore,
        &mut idiag,
        None,
    );
    assert_eq!(idiag.findings, ediag.findings);
    assert!(idiag.advisories.is_empty(), "{:?}", idiag.advisories);
}
