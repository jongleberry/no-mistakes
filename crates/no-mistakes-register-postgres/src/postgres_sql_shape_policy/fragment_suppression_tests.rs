use super::{check_with_files, RULE_ID};
use no_mistakes_core::config::v2::load_v2_config;
use std::path::PathBuf;

// Output cases moved to cli_postgres_snapshot_sql_shape_policy.

fn variant(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-shape-policy/variants")
        .join(name)
}

fn findings(name: &str) -> Vec<(usize, Option<String>)> {
    let root = variant(name);
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = [root.join("src/query.ts")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert!(
        findings.iter().all(|finding| finding.rule == RULE_ID),
        "{findings:?}"
    );
    findings
        .into_iter()
        .map(|finding| (finding.line, finding.target))
        .collect()
}

#[test]
fn complete_execution_filter_keeps_unrelated_fragment_origins() {
    crate::tests::install_for_test();
    let findings = findings("executed-complete-owned");
    let lines = findings.iter().map(|(line, _)| *line).collect::<Vec<_>>();
    assert_eq!(lines, [2, 7], "{findings:?}");
    assert!(findings
        .iter()
        .all(|(_, target)| target.as_deref() == Some("banned-function-call")));
}

#[test]
fn disabled_complete_execution_drops_only_its_own_append_site() {
    crate::tests::install_for_test();
    // The disabled execution is the only append of this token, so its fragment
    // finding must not leak. The call-site finding stays for suppression accounting.
    let owned = findings("complete-suppression-owned");
    let owned_lines = owned.iter().map(|(line, _)| *line).collect::<Vec<_>>();
    assert_eq!(owned_lines, [7], "{owned:#?}");

    // The same token also feeds an unrelated builder. That finding stays on the
    // token line while the disabled call stays on its own line.
    let reuse = findings("complete-suppression-reuse");
    let reuse_lines = reuse.iter().map(|(line, _)| *line).collect::<Vec<_>>();
    assert_eq!(reuse_lines, [2, 5], "{reuse:#?}");
}

#[test]
fn host_suppressed_finite_fragments_still_scan_the_disabled_host() {
    crate::tests::install_for_test();
    let findings = findings("finite-fragments-host-suppressed");
    assert!(
        findings
            .iter()
            .any(|(line, target)| *line == 4 && target.as_deref() == Some("banned-function-call")),
        "{findings:?}"
    );
}
