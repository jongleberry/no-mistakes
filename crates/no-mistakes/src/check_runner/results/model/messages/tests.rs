use no_mistakes::check_ratchet::{BaselineReport, BaselineSite};
use no_mistakes::codebase::rules::{RuleFinding, SuppressedFinding};
use no_mistakes::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes::integration_tests::IntegrationFinding;
use no_mistakes_rule_kernel::suppression::{SuppressionDirective, SuppressionDirectiveKind};
use std::collections::BTreeMap;
use std::path::Path;

fn finding(rule: &str, file: &str, line: usize, message: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: rule.to_owned(),
        file: file.to_owned(),
        line,
        message: message.to_owned(),
        import: None,
        target: None,
        uncovered_lines: Vec::new(),
    }
}

fn suppressed(
    domain: &str,
    rule: &str,
    file: &str,
    line: usize,
    reason: &str,
) -> SuppressedFinding {
    SuppressedFinding {
        domain: domain.to_owned(),
        rule: rule.to_owned(),
        file: file.to_owned(),
        source_file: file.to_owned(),
        line: Some(line),
        reason: reason.to_owned(),
        directive: SuppressionDirective {
            kind: SuppressionDirectiveKind::Line,
            line,
        },
        native_advisory: domain == "advisories",
    }
}

fn site(
    kind: &str,
    file: &str,
    diagnostic_file: Option<&str>,
    line: usize,
    message: &str,
) -> BaselineSite {
    BaselineSite {
        kind: kind.to_owned(),
        file: file.to_owned(),
        diagnostic_file: diagnostic_file.map(str::to_owned),
        line: Some(line),
        fingerprint: format!("{kind}:{file}:{line}"),
        legacy_fingerprints: Vec::new(),
        exemption: None,
        message: Some(message.to_owned()),
        analysis_profiles: Default::default(),
    }
}

fn config_with(rules_yaml: &str) -> NoMistakesConfig {
    let rules: Vec<RuleDef> = serde_yaml::from_str(rules_yaml).unwrap();
    NoMistakesConfig {
        rules,
        ..NoMistakesConfig::default()
    }
}

#[test]
fn apply_entry_messages_routes_unprefixed_advisories_and_integration_findings() {
    let config = config_with(
        "- rule: workflow-topology-policy\n  scope: repository\n  message: Ask CI\n\
         - rule: integration-test-no-mocks\n  scope: repository\n  message: No mocks\n\
         - rule: nextjs-no-api-routes\n  scope: repository\n  message: Next.js\n",
    );
    let mut results = crate::check_runner::empty_results([None]);
    results.rules = vec![
        finding(
            "nextjs-no-api-routes",
            "web/pages/api/orders.ts",
            1,
            "Next.js API route disabled",
        ),
        finding(
            "workflow-topology-policy",
            ".github/workflows/ci.yml",
            2,
            "Ask CI: already prefixed",
        ),
    ];
    results.unprefixed_advisories.insert((
        "workflow-topology-policy".to_owned(),
        ".github/workflows/ci.yml".to_owned(),
        3,
        "unprefixed advisory".to_owned(),
    ));
    results.advisories = vec![
        finding(
            "workflow-topology-policy",
            ".github/workflows/ci.yml",
            3,
            "unprefixed advisory",
        ),
        finding(
            "workflow-topology-policy",
            ".github/workflows/ci.yml",
            4,
            "Ask CI: already prefixed",
        ),
    ];
    results.integration = vec![IntegrationFinding {
        framework: "vitest".to_owned(),
        suite: "integration".to_owned(),
        file: "tests/orders.test.ts".to_owned(),
        line: 5,
        test_name: None,
        describe_path: Vec::new(),
        integration: None,
        message: "mocked module".to_owned(),
    }];
    results.suppressed = vec![
        suppressed(
            "integration",
            "integration-test-no-mocks",
            "tests/orders.test.ts",
            6,
            "mocked helper",
        ),
        suppressed(
            "advisories",
            "workflow-topology-policy",
            ".github/workflows/ci.yml",
            3,
            "unprefixed advisory",
        ),
        suppressed(
            "advisories",
            "workflow-topology-policy",
            ".github/workflows/ci.yml",
            7,
            "Ask CI: already prefixed",
        ),
        suppressed(
            "rules",
            "nextjs-no-api-routes",
            "web/pages/api/orders.ts",
            8,
            "Next.js API route disabled",
        ),
    ];
    results.baseline_ratchet = Some(BaselineReport {
        baseline_file: ".no-mistakes/baseline.json".to_owned(),
        baseline_updated: false,
        counts: BTreeMap::new(),
        new: vec![site(
            "advisory:workflow-topology-policy",
            ".github/workflows/ci.yml",
            None,
            3,
            "unprefixed advisory",
        )],
        baselined: vec![site(
            "advisory:workflow-topology-policy",
            ".github/workflows/ci.yml",
            None,
            4,
            "Ask CI: already prefixed",
        )],
        exempted: vec![site(
            "advisory:workflow-topology-policy",
            "synthetic-key",
            Some(".github/workflows/ci.yml"),
            3,
            "unprefixed advisory",
        )],
        stale: Vec::new(),
        growth: Vec::new(),
    });

    results
        .apply_entry_messages(Path::new("."), &config)
        .unwrap();

    assert_eq!(
        results.rules[0].message,
        "Next.js: Next.js API route disabled"
    );
    assert_eq!(results.rules[1].message, "Ask CI: already prefixed");
    assert_eq!(results.advisories[0].message, "Ask CI: unprefixed advisory");
    assert_eq!(results.advisories[1].message, "Ask CI: already prefixed");
    assert_eq!(results.integration[0].message, "No mocks: mocked module");
    assert_eq!(results.suppressed[0].reason, "No mocks: mocked helper");
    assert_eq!(results.suppressed[1].reason, "Ask CI: unprefixed advisory");
    assert_eq!(results.suppressed[2].reason, "Ask CI: already prefixed");
    assert_eq!(
        results.suppressed[3].reason,
        "Next.js: Next.js API route disabled"
    );
    let report = results.baseline_ratchet.unwrap();
    assert_eq!(
        report.new[0].message.as_deref(),
        Some("Ask CI: unprefixed advisory")
    );
    assert_eq!(
        report.baselined[0].message.as_deref(),
        Some("Ask CI: already prefixed")
    );
    assert_eq!(
        report.exempted[0].message.as_deref(),
        Some("Ask CI: unprefixed advisory")
    );
}
