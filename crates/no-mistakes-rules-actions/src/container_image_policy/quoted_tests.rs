use super::*;
use tests::*;
#[test]
fn quoted_defaults_and_crlf() {
    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let crlf_df = format!(
        "ARG ESC=\"ghcr.io/acme/app:1\\\"\"\r\nARG FLAG=\"\\$UNSET\"\r\nARG BASE=ghcr.io/acme/app:1@sha256:{DIGEST}\r\nFROM \\\r\n${{MISSING:-$BASE}}\r\nFROM ${{FLAG:+ghcr.io/acme/app:1@sha256:{DIGEST}}}\r\nFROM $UNSET_BASE\r\n"
    );
    scan_dockerfile_source(
        "Dockerfile.crlf",
        &crlf_df,
        &opts,
        Unanalyzable::Advise,
        &mut diag,
    );
    assert!(diag.findings.is_empty(), "{:?}", diag.findings);
    assert_eq!(diag.advisories.len(), 1, "{:?}", diag.advisories);
    assert_eq!(diag.advisories[0].line, 7);

    let no_digest = compiled(&["ghcr.io/acme/"], false);
    let mut quoted_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.quoted",
        "FROM \"ghcr.io/acme/app:1\"\nFROM 'ghcr.io/acme/app:1'\nFROM ghcr.io/acme/app:1\n",
        &no_digest,
        Unanalyzable::Advise,
        &mut quoted_diag,
    );
    let mut unres_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.unres",
        "ARG RAW=evil.io/tool:1\nARG IMAGE=${RAW#unused}\nFROM ${IMAGE:-ghcr.io/acme/safe:1}\n",
        &no_digest,
        Unanalyzable::Advise,
        &mut unres_diag,
    );
    assert_eq!(
        unres_diag.advisories.len(),
        1,
        "{:?}",
        unres_diag.advisories
    );
    let mut mod_q = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.mq",
        "ARG FLAG=${UNSET:-''}\nFROM ${FLAG:+ghcr.io/acme/}${FLAG:-evil.io/}tool:1\n",
        &no_digest,
        Unanalyzable::Advise,
        &mut mod_q,
    );
    assert_eq!(mod_q.findings.len(), 1, "{:?}", mod_q.findings);
    let mut mod_cont = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.mc",
        "ARG FLAG=${UNSET:-\\\n}\nFROM ${FLAG:+ghcr.io/acme/}${FLAG:-evil.io/}tool:1\n",
        &no_digest,
        Unanalyzable::Advise,
        &mut mod_cont,
    );
    assert_eq!(mod_cont.findings.len(), 1, "{:?}", mod_cont.findings);
    for arg in [
        "TARGETARCH",
        "TARGETSTAGE",
        "TARGETOSVERSION",
        "BUILDOSVERSION",
    ] {
        let mut diag = AnalysisDiagnostics::default();
        let source = format!("FROM ${{{arg}:-ghcr.io/acme/tool:1}}\n");
        scan_dockerfile_source(
            "Dockerfile.builtin",
            &source,
            &no_digest,
            Unanalyzable::Advise,
            &mut diag,
        );
        assert!(
            diag.findings.is_empty() && diag.advisories.len() == 1,
            "{arg}: {:?} {:?}",
            diag.findings,
            diag.advisories
        );
    }
    let mut plat_def = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.platdef",
        "ARG TARGETSTAGE=release\nFROM ghcr.io/acme/tool-${TARGETSTAGE}:1\n",
        &no_digest,
        Unanalyzable::Advise,
        &mut plat_def,
    );
    assert!(
        plat_def.findings.is_empty() && plat_def.advisories.is_empty(),
        "{:?} {:?}",
        plat_def.findings,
        plat_def.advisories
    );
    assert!(
        quoted_diag.findings.is_empty() && quoted_diag.advisories.is_empty(),
        "{:?} {:?}",
        quoted_diag.findings,
        quoted_diag.advisories
    );

    let big_str = "x".repeat(60_000);
    for src in [
        format!("ARG Q='{big_str}{big_str}'\n"),
        format!("ARG A={big_str}\nARG B={big_str}\nARG C={big_str}\nARG D={big_str}\nARG E={big_str}\nFROM scratch\n"),
        format!("ARG BIG={big_str}\nFROM $BIG$BIG\nFROM alpine:3.20\n"),
        format!("ARG BIG={big_str}\nFROM scratch\nCOPY --from=$BIG$BIG /a /b\n"),
    ] {
        let mut d = AnalysisDiagnostics::default();
        scan_dockerfile_source("Dockerfile.lim", &src, &opts, Unanalyzable::Advise, &mut d);
        assert_eq!(d.advisories.len(), 1, "{:?}", d.advisories);
    }
}
