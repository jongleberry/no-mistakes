use super::{check_source, unresolved, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

#[test]
fn inherited_writes_and_explicit_permissions_match_saved_workflows() {
    let inherited = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/fail/.github/workflows/inherited.yml");
    let out = check_source(
        ".github/workflows/inherited.yml",
        inherited,
        Unanalyzable::Report,
        false,
    );
    assert_eq!(out.findings.len(), 2);
    assert_eq!(out.findings[0].rule, RULE_ID);
    assert_eq!(out.findings[0].target.as_deref(), Some("build"));
    assert_eq!(out.findings[0].line, 8);
    assert!(out.findings[0].message.contains("id-token: write"));
    assert_eq!(out.findings[1].target.as_deref(), Some("call"));

    let write_all = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/fail/.github/workflows/write-all.yaml");
    let out = check_source(
        ".github/workflows/write-all.yaml",
        write_all,
        Unanalyzable::Report,
        false,
    );
    assert_eq!(out.findings.len(), 2);
    assert!(out.findings[0].message.contains("write-all"));

    let clean = check_source(
        ".github/workflows/ci.yml",
        "permissions: read-all\njobs:\n  test:\n    runs-on: ubuntu-latest\n",
        Unanalyzable::Report,
        true,
    );
    assert!(clean.findings.is_empty());
    assert!(clean.advisories.is_empty());
}

#[test]
fn unresolved_and_merge_shapes_honor_unanalyzable_policy() {
    let malformed = check_source(
        ".github/workflows/bad.yml",
        "jobs: [\n",
        Unanalyzable::Report,
        false,
    );
    assert_eq!(malformed.findings.len(), 1);
    assert_eq!(
        malformed.findings[0].target.as_deref(),
        Some("unanalyzable")
    );

    let not_map = check_source(
        ".github/workflows/list.yml",
        "- item\n",
        Unanalyzable::Ignore,
        false,
    );
    assert!(not_map.findings.is_empty());
    assert!(not_map.advisories.is_empty());

    let advised = check_source(
        ".github/workflows/unknown.yml",
        "permissions:\n  unknown-scope: read\njobs:\n  build:\n    runs-on: ubuntu-latest\n",
        Unanalyzable::Advise,
        false,
    );
    assert!(advised.findings.is_empty());
    assert_eq!(advised.advisories.len(), 1);

    let edge = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/edge/.github/workflows/job-merge.yml");
    let out = check_source(
        ".github/workflows/job-merge.yml",
        edge,
        Unanalyzable::Report,
        false,
    );
    assert_eq!(out.findings.len(), 2);
    assert!(out
        .findings
        .iter()
        .any(|f| f.target.as_deref() == Some("merged") && f.message.contains("cannot determine")));

    let missing_perm = check_source(
        ".github/workflows/req.yml",
        "jobs:\n  build:\n    runs-on: ubuntu-latest\n",
        Unanalyzable::Report,
        true,
    );
    assert_eq!(missing_perm.findings.len(), 1);
    assert_eq!(missing_perm.findings[0].target.as_deref(), Some("workflow"));
    assert_eq!(unresolved("a.yml", 3, "j", "r").line, 3);
}
