use super::*;

#[cfg(unix)]
#[test]
fn source_lookup_keeps_a_literal_backslash_in_the_native_name() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/queue-suppression");
    let workspace = crate::test_support::materialize_saved_fixture(&fixture);
    let root = workspace.path();
    let path = root.join(r"dir\usage.ts");
    std::fs::rename(root.join("usage.ts"), &path).unwrap();
    let sources = crate::codebase::rules::source_store_for_files(&[path]);
    let mut files = BTreeMap::new();

    assert_eq!(
        line_at(
            &mut files,
            &sources,
            root,
            (r"dir\usage.ts", 1, "queues-check")
        )
        .0,
        "// no-mistakes-disable-next-line queues-check"
    );
    assert_eq!(
        line_at(
            &mut files,
            &sources,
            root,
            ("dir/usage.ts", 1, "queues-check")
        ),
        ("", None)
    );
}

#[cfg(unix)]
#[test]
fn guarded_outside_workflow_symlink_is_not_read_for_baseline_fingerprinting() {
    let root = crate::test_support::rule_fixture_root("github-actions-runner-policy")
        .join("symlink-root")
        .canonicalize()
        .unwrap();
    let rel = ".github/workflows/outside.yml";
    let outside = root.join(rel);
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&outside));
    sources.guard_workflows([outside]);
    let mut files = BTreeMap::new();
    assert_eq!(
        line_at(
            &mut files,
            &sources,
            &root,
            (rel, 1, "github-actions-runner-policy")
        ),
        ("", None)
    );

    let finding = crate::codebase::rules::SuppressedFinding {
        domain: "advisories".into(),
        rule: "github-actions-runner-policy".into(),
        file: rel.into(),
        source_file: rel.into(),
        line: Some(1),
        directive: no_mistakes_rule_kernel::suppression::SuppressionDirective {
            kind: no_mistakes_rule_kernel::suppression::SuppressionDirectiveKind::Line,
            line: 1,
        },
        reason: String::new(),
        native_advisory: true,
    };
    let sites = crate::check_ratchet::advisories::sites(
        &root,
        &sources,
        &Default::default(),
        &Default::default(),
        &[],
        &[finding],
        &mut crate::check_ratchet::advisories::SqlFingerprints::default(),
    );
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].exemption, None);
    assert_eq!(sources.physical_read_count(), 0);
}

#[test]
fn baseline_fingerprints_use_the_finding_rules_source_lines() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-duplicate-bodies/line-endings")
        .canonicalize()
        .unwrap();
    let file = "mixed.test.js";
    let path = root.join(file);
    let sources = crate::codebase::rules::source_store_for_files(&[path]);
    let duplicate = crate::codebase::rules::test_no_duplicate_bodies::RULE_ID;
    let email = "test-email-domain-policy";
    let message = "test advisory";
    let findings = [duplicate, email].map(|rule| crate::codebase::rules::RuleFinding {
        rule: rule.into(),
        file: file.into(),
        line: 5,
        message: message.into(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    });
    let sites = crate::check_ratchet::advisories::sites(
        &root,
        &sources,
        &Default::default(),
        &Default::default(),
        &findings,
        &[],
        &mut Default::default(),
    );
    let expected = [
        (
            duplicate,
            r#"test("second catalog read", () => { readCatalog(); });"#,
        ),
        (
            email,
            r#"const unexpectedEmail = "unexpected@example.com";"#,
        ),
    ];
    for (rule, source) in expected {
        let site = sites
            .iter()
            .find(|site| site.kind == format!("advisory:{rule}"))
            .unwrap();
        assert_eq!(
            site.fingerprint,
            crate::check_ratchet::fingerprint(["line", source, "", ""])
        );
    }
}
