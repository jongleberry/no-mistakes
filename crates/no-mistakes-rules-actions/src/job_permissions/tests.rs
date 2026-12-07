use super::{check_source, unresolved, validate_options, Options, PermissionLevel, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use std::collections::BTreeMap;

#[test]
fn inherited_writes_and_explicit_permissions_match_saved_workflows() {
    let opts = Options::default();
    let inherited = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/fail/.github/workflows/inherited.yml");
    let out = check_source(
        ".github/workflows/inherited.yml",
        inherited,
        Unanalyzable::Report,
        &opts,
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
        &opts,
    );
    assert_eq!(out.findings.len(), 2);
    assert!(out.findings[0].message.contains("write-all"));

    let req_opts = Options {
        require_workflow_permissions: true,
        ..Default::default()
    };
    let clean = check_source(
        ".github/workflows/ci.yml",
        "permissions: read-all\njobs:\n  test:\n    runs-on: ubuntu-latest\n",
        Unanalyzable::Report,
        &req_opts,
    );
    assert!(clean.findings.is_empty());
    assert!(clean.advisories.is_empty());
}

#[test]
fn unresolved_and_merge_shapes_honor_unanalyzable_policy() {
    let opts = Options::default();
    let malformed = check_source(
        ".github/workflows/bad.yml",
        "jobs: [\n",
        Unanalyzable::Report,
        &opts,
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
        &opts,
    );
    assert!(not_map.findings.is_empty());
    assert!(not_map.advisories.is_empty());

    let advised = check_source(
        ".github/workflows/unknown.yml",
        "permissions:\n  unknown-scope: read\njobs:\n  build:\n    runs-on: ubuntu-latest\n",
        Unanalyzable::Advise,
        &opts,
    );
    assert!(advised.findings.is_empty());
    assert_eq!(advised.advisories.len(), 1);

    let edge = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/edge/.github/workflows/job-merge.yml");
    let out = check_source(
        ".github/workflows/job-merge.yml",
        edge,
        Unanalyzable::Report,
        &opts,
    );
    assert_eq!(out.findings.len(), 2);
    assert!(out
        .findings
        .iter()
        .any(|f| f.target.as_deref() == Some("merged") && f.message.contains("cannot determine")));

    let req_opts = Options {
        require_workflow_permissions: true,
        ..Default::default()
    };
    let missing_perm = check_source(
        ".github/workflows/req.yml",
        "jobs:\n  build:\n    runs-on: ubuntu-latest\n",
        Unanalyzable::Report,
        &req_opts,
    );
    assert_eq!(missing_perm.findings.len(), 1);
    assert_eq!(missing_perm.findings[0].target.as_deref(), Some("workflow"));
    assert_eq!(unresolved("a.yml", 3, "j", "r").line, 3);
}

#[test]
fn ceilings_enforce_default_per_job_raises_and_read_write_all() {
    let opts = Options {
        default_ceiling: Some(BTreeMap::from([(
            "contents".to_owned(),
            PermissionLevel::Read,
        )])),
        ceilings: BTreeMap::from([(
            ".github/workflows/per-job-raise.yml#shard-coverage".to_owned(),
            BTreeMap::from([("actions".to_owned(), PermissionLevel::Read)]),
        )]),
        ..Default::default()
    };
    assert!(validate_options(&opts).is_ok());

    let default_wf = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/ceiling/.github/workflows/default-ceiling.yml");
    let out = check_source(
        ".github/workflows/default-ceiling.yml",
        default_wf,
        Unanalyzable::Report,
        &opts,
    );
    let targets: Vec<_> = out
        .findings
        .iter()
        .filter_map(|f| f.target.as_deref())
        .collect();
    assert_eq!(targets, ["write-actions", "read-all-job", "write-all-job"]);
    assert!(out.findings[1]
        .message
        .contains("actions: read (ceiling: none)"));
    assert!(!out.findings[1].message.contains("copilot-requests"));
    assert!(out.findings[2]
        .message
        .contains("contents: write (ceiling: read)"));
    assert!(out.findings[2]
        .message
        .contains("copilot-requests: write (ceiling: none)"));

    let raise_wf = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/ceiling/.github/workflows/per-job-raise.yml");
    let out = check_source(
        ".github/workflows/per-job-raise.yml",
        raise_wf,
        Unanalyzable::Report,
        &opts,
    );
    let targets: Vec<_> = out
        .findings
        .iter()
        .filter_map(|f| f.target.as_deref())
        .collect();
    assert_eq!(targets, ["shard-coverage-write", "plain-shard"]);

    let unspecified = include_str!("../../../../test-cases/rules/github-actions-job-permissions/fixture/ceiling/.github/workflows/unspecified-perms.yml");
    let out = check_source(
        ".github/workflows/unspecified-perms.yml",
        unspecified,
        Unanalyzable::Advise,
        &opts,
    );
    assert!(out.findings.is_empty());
    assert_eq!(out.advisories.len(), 1);
    assert_eq!(out.advisories[0].target.as_deref(), Some("unspecified"));
}

#[test]
fn ceiling_validation_rejects_invalid_scopes_and_selectors() {
    let bad_default = Options {
        default_ceiling: Some(BTreeMap::from([(
            "bogus".to_owned(),
            PermissionLevel::Read,
        )])),
        ..Default::default()
    };
    assert!(validate_options(&bad_default).is_err());

    for bad_key in [
        "",
        " .github/workflows/ci.yml",
        "./.github/workflows/ci.yml",
        "/repo/.github/workflows/ci.yml",
        ".github/workflows/sub/ci.yml",
        "ci.yml",
        ".github/actions/a/action.yml",
        ".github/workflows/ci.yml#",
        ".github/workflows/ci.yml# ",
        ".github/workflows/ci.yml#bad job",
        ".github/workflows/ci.yml#1bad",
        "#job",
        ".github/workflows/ci.yml#a#b",
    ] {
        let opts = Options {
            ceilings: BTreeMap::from([(bad_key.to_owned(), BTreeMap::new())]),
            ..Default::default()
        };
        assert!(validate_options(&opts).is_err(), "{bad_key:?}");
    }

    for good_key in [
        ".github/workflows/build#linux.yml",
        ".github/workflows/build#linux.yml#test_1-a",
    ] {
        let opts = Options {
            ceilings: BTreeMap::from([(good_key.to_owned(), BTreeMap::new())]),
            ..Default::default()
        };
        assert!(validate_options(&opts).is_ok(), "{good_key:?}");
    }

    let bad_ceiling_scope = Options {
        ceilings: BTreeMap::from([(
            ".github/workflows/ci.yml".to_owned(),
            BTreeMap::from([("not-a-scope".to_owned(), PermissionLevel::None)]),
        )]),
        ..Default::default()
    };
    assert!(validate_options(&bad_ceiling_scope).is_err());
}
