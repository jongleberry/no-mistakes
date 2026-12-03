use super::{scan_document, AnalysisDiagnostics, Unanalyzable};
use crate::codebase::rules::github_actions_workflow_files::yaml_images::MAX_ALIAS_FINDING_BYTES;
use crate::codebase::yaml_document::Document;
use crate::codebase::rules::container_image_policy::tests::compiled;

#[test]
fn truncating_alias_advisories_still_checks_later_literal_images() {
    let text = "a".repeat(MAX_ALIAS_FINDING_BYTES / 2);
    let source = format!(
        "x-image: &image ${{{{ matrix.{text} }}}}\njobs:\n  first:\n    container: *image\n  second:\n    container: *image\n  third:\n    container: *image\n  last:\n    container: redis:7\n"
    );
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
        None,
    );
    assert_eq!(diagnostics.advisories.len(), 2);
    assert_eq!(diagnostics.advisories[0].line, 4);
    assert_eq!(diagnostics.advisories[1].line, 6);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].line, 10);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn distinct_alias_advisories_report_the_budget_warning_once() {
    use crate::codebase::ts_source::DisableCommentIndex;
    use std::fmt::Write;

    let text = "a".repeat(MAX_ALIAS_FINDING_BYTES / 2);
    let mut source = String::new();
    for index in 0..4 {
        writeln!(source, "x-image-{index}: &image{index} ${{{{ matrix.image{index}.{text} }}}}").unwrap();
    }
    source.push_str("jobs:\n");
    for index in 0..4 {
        writeln!(source, "  job-{index}:\n    container: *image{index}").unwrap();
    }
    source.push_str("  suppressed-later:\n    container: *image1 # no-mistakes-disable-line container-image-policy: fixture\n");
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);

    let suppression = DisableCommentIndex::new(source.as_str());
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
        Some(&suppression),
    );

    let budget_warnings = diagnostics
        .advisories
        .iter()
        .filter(|finding| finding.message.contains("YAML image advisories exceeded their byte budget"))
        .count();
    assert_eq!(budget_warnings, 1, "{:?}", diagnostics.advisories);
    assert!(diagnostics.advisories.iter().any(|finding| {
        finding.line == source.lines().count() && finding.message.contains("matrix.image1")
    }), "{:?}", diagnostics.advisories);
}

#[test]
fn aliased_jobs_skip_malformed_shapes_and_continue_scanning_images() {
    let source = concat!(
        "x-jobs: &job-list\n",
        "  scalar-job: invalid\n",
        "  invalid-container:\n",
        "    container: [redis:7]\n",
        "  invalid-service:\n",
        "    services:\n",
        "      database:\n",
        "        image: [redis:7]\n",
        "  later:\n",
        "    services:\n",
        "      database: redis:7\n",
        "    steps:\n",
        "      - uses: docker://redis:7\n",
        "jobs: *job-list\n",
    );
    let (doc, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);

    let mut workflow = AnalysisDiagnostics::default();
    let options = compiled(&["ghcr.io/acme/"], false);
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &options,
        Unanalyzable::Advise,
        &mut workflow,
        None,
    );
    assert_eq!(workflow.advisories.len(), 2, "{:?}", workflow.advisories);
    assert!(workflow
        .findings
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("redis:7"))
        .count()
        >= 2);

    let action_source = concat!(
        "runs:\n",
        "  using: composite\n",
        "  steps:\n",
        "    - uses: docker://redis:7\n",
        "    - uses: docker://ghcr.io/acme/worker:1\n",
    );
    let (doc, incomplete) = Document::parse_with_comments(action_source);
    assert_eq!(incomplete, None);
    let mut action = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/actions/build/action.yml",
        &options,
        Unanalyzable::Advise,
        &mut action,
        None,
    );
    assert_eq!(action.findings.len(), 1, "{:?}", action.findings);
    assert_eq!(action.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn unsupported_yaml_collections_leave_following_documents_and_jobs_visible() {
    let workflow = concat!(
        "jobs: []\n",
        "---\n",
        "jobs:\n",
        "  invalid:\n",
        "    services: disabled\n",
        "    steps: true\n",
        "  valid:\n",
        "    services:\n",
        "      disabled: null\n",
        "      enabled:\n",
        "        image: redis:7\n",
    );
    let options = compiled(&["ghcr.io/acme/"], false);
    for (source, rel, image) in [
        (workflow, ".github/workflows/ci.yml", "redis:7"),
        (
            "runs: {steps: true}\n---\nruns: {steps: [{uses: 'docker://busybox:1'}]}\n",
            ".github/actions/build/action.yml",
            "busybox:1",
        ),
    ] {
        let (doc, incomplete) = Document::parse_with_comments(source);
        assert_eq!(incomplete, None);
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_document(&doc, 0, rel, &options, Unanalyzable::Report, &mut diagnostics, None);
        assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
        assert_eq!(diagnostics.findings[0].target.as_deref(), Some(image));
    }
}

#[test]
fn suppressed_alias_findings_do_not_hide_a_later_job() {
    use crate::codebase::ts_source::DisableCommentIndex;
    use no_mistakes_rule_kernel::suppression::retain_unsuppressed_with_index;

    let image = "a".repeat(40_000);
    let steps = format!("  - uses: docker://registry.example/{image}:1\n").repeat(40);
    let source = format!(
        "x-steps: &steps\n{steps}jobs:\n  ignored:\n    steps: *steps # no-mistakes-disable-line container-image-policy: fixture\n  also-ignored:\n    steps: *steps # no-mistakes-disable-line container-image-policy: second fixture\n  kept:\n    container: redis:7\n"
    );
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let index = DisableCommentIndex::new(source.as_str());
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
        Some(&index),
    );
    assert!(diagnostics.advisories.is_empty());
    assert!(diagnostics.findings.len() > 1, "retain suppressed rows for accounting within the cap");
    assert_eq!(diagnostics.findings.iter().filter(|finding| finding.line == 46).count(), 1);
    retain_unsuppressed_with_index(&mut diagnostics.findings, &index);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn parallel_step_aliases_stop_cycles_and_bound_nesting() {
    use std::fmt::Write;

    let mut cyclic = AnalysisDiagnostics::default();
    let source = concat!(
        "x-loop: &loop\n  - parallel: *loop\n",
        "jobs:\n  check:\n    steps:\n",
        "      - parallel: *loop\n",
        "      - parallel: invalid\n",
        "      - uses: docker://registry.example/check:1\n",
    );
    let (doc, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);
    let options = compiled(&["ghcr.io/acme/"], false);
    scan_document(&doc, 0, ".github/workflows/ci.yml", &options, Unanalyzable::Report, &mut cyclic, None);
    assert_eq!(cyclic.findings.len(), 1, "{:?}", cyclic.findings);
    assert_eq!(cyclic.findings[0].target.as_deref(), Some("registry.example/check:1"));

    let mut nested = String::from("x-step-0: &step0\n  - uses: docker://ghcr.io/acme/check:1\n");
    for depth in 1..=257 {
        writeln!(nested, "x-step-{depth}: &step{depth}\n  - parallel: *step{}", depth - 1).unwrap();
    }
    nested.push_str("jobs:\n  check:\n    steps:\n      - parallel: *step257\n");
    let (doc, incomplete) = Document::parse_with_comments(&nested);
    assert_eq!(incomplete, None);
    let mut bounded = AnalysisDiagnostics::default();
    scan_document(&doc, 0, ".github/workflows/ci.yml", &options, Unanalyzable::Advise, &mut bounded, None);
    assert!(bounded.findings.is_empty());
    assert_eq!(bounded.advisories.len(), 1);
    assert!(bounded.advisories[0].message.contains("traversal exceeded"));
}

#[test]
fn rust_rule_entrypoint_rejects_invalid_application_options() {
    use crate::codebase::rules::container_image_policy::{check, RULE_ID};

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    for (fields, expected) in [
        ("    options: { unknown: true }", "unknown"),
        ("    options: { allowedRegistries: [] }", "allowedRegistries"),
        ("    include: [\"[bad\"]\n    options: { allowedRegistries: [ghcr.io] }", "[bad"),
        ("    options: { allowedRegistries: [ghcr.io], unanalyzable: unknown }", "unanalyzable"),
    ] {
        let source = format!("rules:\n  - rule: {RULE_ID}\n    scope: repository\n{fields}\n");
        let config = serde_yaml::from_str(&source).unwrap();
        let error = check(&root, &config).unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
}

#[test]
fn oversized_aliased_registry_violation_stays_blocking() {
    use crate::codebase::rules::container_image_policy::RULE_ID;
    use crate::codebase::ts_source::DisableCommentIndex;
    use no_mistakes_rule_kernel::suppression::retain_unsuppressed_with_index;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("alias-finding-budget");
    let rel = ".github/workflows/ci.yml";
    let source = std::fs::read_to_string(root.join(rel)).unwrap();
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let suppression = DisableCommentIndex::new(&*source);
    let domain = "r".repeat(45);
    let allowed: Vec<_> = (0..=MAX_ALIAS_FINDING_BYTES / 64)
        .map(|index| format!("candidate-{index:05}.{domain}.example"))
        .collect();
    let allowed_refs: Vec<_> = allowed.iter().map(String::as_str).collect();
    let opts = compiled(&allowed_refs, false);

    for policy in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_document(&doc, 0, rel, &opts, policy, &mut diagnostics, Some(&suppression));
        retain_unsuppressed_with_index(&mut diagnostics.findings, &suppression);
        assert_eq!(diagnostics.findings.len(), 1);
        assert_eq!(diagnostics.findings[0].line, 4);
        assert!(diagnostics.findings[0].message.contains("YAML image findings exceeded their byte budget"));
        assert!(diagnostics.findings[0].message.len() < 256);
        assert!(diagnostics.advisories.is_empty());
    }
}
