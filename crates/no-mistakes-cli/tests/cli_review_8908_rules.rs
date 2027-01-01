use super::check_json_case::case;
use super::check_json_snapshot::assert_saved_fixture;

#[test]
fn review_8908_rule_reports() {
    let cases = ["20", "98", "135", "136", "142", "205", "283"].map(|row| {
        case(
            row,
            &format!("test-cases/codebase-analysis/review-{row}/fixture"),
            ".no-mistakes.yml",
        )
    });
    assert_saved_fixture("review_8908", &cases);
}

#[test]
fn review_8908_terraform_references() {
    let cases = ["conditional", "direct"].map(|name| {
        case(
            name,
            "test-cases/rules/csp-allowed-origins/fixture/report-only",
            &format!("{name}.yml"),
        )
    });
    assert_saved_fixture("review_8908_terraform", &cases);
}

#[test]
fn unreported_clients_11105() {
    let cases = ["unreported-clients", "queue-barrels", "transaction-spreads"].map(|name| {
        case(
            name,
            &format!("test-cases/codebase-analysis/{name}/fixture"),
            ".no-mistakes.yml",
        )
    });
    assert_saved_fixture("unreported_clients_11105", &cases);
}

#[test]
fn namespace_receivers() {
    let cases = [
        case(
            "followups",
            "test-cases/codebase-analysis/namespace-followups/fixture",
            ".no-mistakes.yml",
        ),
        case(
            "members",
            "test-cases/codebase-analysis/namespace-receivers/fixture",
            ".no-mistakes.yml",
        ),
    ];
    assert_saved_fixture("namespace_receivers", &cases);
}

#[test]
fn client_factory_results_and_inferred_pool() {
    let cases = [
        "client-factory-results",
        "inferred-transaction-pool",
        "bun-star-retries",
    ]
    .map(|name| {
        case(
            name,
            &format!("test-cases/codebase-analysis/{name}/fixture"),
            ".no-mistakes.yml",
        )
    });
    assert_saved_fixture("client_factory_results_and_inferred_pool", &cases);
}
