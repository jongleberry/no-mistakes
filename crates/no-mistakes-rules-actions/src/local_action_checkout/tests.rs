use super::scan::check_source;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

#[test]
fn checkout_state_is_per_job_and_action_path() {
    let source = include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/unit/.github/workflows/order.yml");
    let value = serde_yaml::from_str(source).unwrap();
    let output = check_source(
        ".github/workflows/order.yml",
        source,
        &value,
        Unanalyzable::Report,
    );
    let lines: Vec<_> = output.findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [6, 22, 28, 33, 40, 43, 47, 51]);
    assert!(output.advisories.is_empty());
    for finding in output.findings {
        assert_eq!(finding.rule, super::RULE_ID);
        assert!(source
            .lines()
            .nth(finding.line - 1)
            .unwrap()
            .contains("uses: ./actions/"));
        assert!(finding
            .message
            .contains("before an unconditional root self checkout"));
    }
}

#[test]
fn literal_root_paths_sparse_ancestors_and_restoration_are_required() {
    let source = include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/unit/.github/workflows/edges.yml");
    let value = serde_yaml::from_str(source).unwrap();
    let output = check_source(
        ".github/workflows/edges.yml",
        source,
        &value,
        Unanalyzable::Report,
    );
    let lines: Vec<_> = output.findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [9, 15, 24, 41]);
    assert!(output.advisories.is_empty());
}

#[test]
fn flow_quoted_keys_and_block_scalars_keep_authored_uses_lines() {
    for (name, source, lines) in [
        ("forms.yml", include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/locations/.github/workflows/forms.yml"), vec![5, 7, 9]),
        ("root-flow.yml", include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/locations/.github/workflows/root-flow.yml"), vec![2]),
        ("paths.yml", include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/locations/.github/workflows/paths.yml"), vec![7, 18, 19]),
    ] {
        let value = serde_yaml::from_str(source).unwrap();
        let output = check_source(name, source, &value, Unanalyzable::Report);
        assert_eq!(output.findings.iter().map(|finding| finding.line).collect::<Vec<_>>(), lines, "{name}");
    }
}

#[test]
fn nonstatic_shapes_and_sparse_values_do_not_prove_checkout() {
    let source = include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/boundaries/.github/workflows/shapes.yml");
    let value = serde_yaml::from_str(source).unwrap();
    let output = check_source(
        ".github/workflows/shapes.yml",
        source,
        &value,
        Unanalyzable::Report,
    );
    assert_eq!(
        output
            .findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [16, 20, 24, 28, 32, 36]
    );
}

#[test]
fn location_collection_tolerates_saved_malformed_and_nonmapping_jobs() {
    for source in [
        include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/diagnostics/.github/workflows/malformed.yml"),
        include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/diagnostics/.github/workflows/shape.yml"),
    ] {
        assert!(super::locations::collect(source).is_empty());
    }
}

#[test]
fn sparse_exclusions_do_not_prove_checkout_or_erase_prior_readiness() {
    let source = include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/exclusions/.github/workflows/exclusions.yml");
    let value = serde_yaml::from_str(source).unwrap();
    let output = check_source(
        ".github/workflows/exclusions.yml",
        source,
        &value,
        Unanalyzable::Report,
    );
    assert_eq!(
        output
            .findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [10]
    );
    assert!(output.advisories.is_empty());
}

#[test]
fn reserved_diagnostic_job_name_still_produces_definite_findings() {
    let source = include_str!("../../../../test-cases/rules/github-actions-local-action-checkout/fixture/named-job/.github/workflows/named.yml");
    let value = serde_yaml::from_str(source).unwrap();
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let output = check_source(".github/workflows/named.yml", source, &value, policy);
        assert_eq!(output.findings.len(), 1);
        assert_eq!(output.findings[0].target.as_deref(), Some("unanalyzable#1"));
        assert!(output.advisories.is_empty());
    }
}
