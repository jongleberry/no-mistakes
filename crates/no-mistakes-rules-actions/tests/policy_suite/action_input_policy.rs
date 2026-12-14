use crate::common::{load_rule_config, rel_slash, rule_dir, rule_fixture_root, suppress_findings};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::action_input_policy::{policy, scan, Options, RULE_ID};
use serde_yaml::Value;

fn run_file(case: &str, relative: &str, config_name: &str) -> Vec<RuleFinding> {
    let root = rule_fixture_root(RULE_ID).join(case);
    let config_path = rule_dir(RULE_ID).join("configs").join(config_name);
    let (raw, _, _): (Options, _, _) = load_rule_config(&config_path, RULE_ID);
    let opts = policy::compile(raw).unwrap();
    let path = root.join(relative);
    let source = std::fs::read_to_string(&path).unwrap();
    let trimmed = source.trim_start_matches('\u{feff}');
    let Ok(value) = serde_yaml::from_str::<Value>(trimmed) else {
        return Vec::new();
    };
    let rel = rel_slash(&root, &path);
    let mut findings = scan::check_parsed(&rel, trimmed, &value, &opts);
    suppress_findings(&root, &mut findings);
    findings
}

fn run_case(case: &str, config_name: &str) -> Vec<RuleFinding> {
    let name = if case == "invalid" {
        ".github/workflows/broken.yml"
    } else {
        ".github/workflows/widgets.yml"
    };
    run_file(case, name, config_name)
}

#[test]
fn violations_report_required_banned_and_pinned_refs_only() {
    let findings = run_case("violations", "policy.yml");
    assert_eq!(findings.len(), 8, "{findings:?}");
    let messages: Vec<_> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    for needle in [
        "banned input `cache`",
        "banned input `runtime-version`",
        "runtime-version-file",
        "package-manager-cache",
        "banned input `overwrite`",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(needle)),
            "{needle}: {messages:?}"
        );
    }
    assert!(messages
        .iter()
        .any(|message| message.contains("keep-days") && message.contains("30")));
    assert!(messages
        .iter()
        .any(|message| message.contains("replace") && message.contains("false")));
    assert!(messages
        .iter()
        .all(|message| !message.contains("checkout-orders")));
    assert!(messages
        .iter()
        .all(|message| !message.contains("matrix.widget")));
    assert!(findings.iter().all(|finding| finding.rule == RULE_ID));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("publish pinned widgets")));
}

#[test]
fn matching_values_and_unnamed_actions_stay_silent() {
    assert!(run_case("pass", "policy.yml").is_empty());
}

#[test]
fn line_disable_hides_one_step_and_file_disable_hides_the_file() {
    let findings = run_case("disabled-line", "policy.yml");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("open widget"), "{findings:?}");
    assert!(run_case("disabled-file", "policy.yml").is_empty());
}

#[test]
fn saved_call_fixtures_report_composite_reusable_and_merge_shapes() {
    let composite = run_file(
        "composite",
        ".github/actions/publish-widget/action.yml",
        "policy.yml",
    );
    assert_eq!(composite.len(), 1, "{composite:?}");
    assert!(composite[0]
        .message
        .contains("composite step \"publish widgets\""));
    let reusable = run_file("reusable", ".github/workflows/widgets.yml", "policy.yml");
    assert_eq!(reusable.len(), 2, "{reusable:?}");
    assert!(reusable.iter().any(|finding| {
        finding.message.contains("job \"publish\" calls") && finding.message.contains("30")
    }));
    assert!(reusable.iter().any(|finding| {
        finding.message.contains("job \"pack\" calls")
            && finding
                .message
                .contains("without required input `keep-days`")
    }));
    let merged = run_file("merge-keys", ".github/workflows/widgets.yml", "policy.yml");
    assert_eq!(merged.len(), 4, "{merged:?}");
    assert!(merged.iter().any(|finding| {
        finding.line == 13
            && finding.message.contains("publish nested inputs")
            && finding
                .message
                .contains("without required input `keep-days`")
    }));
    assert!(merged.iter().any(|finding| {
        finding.line == 13
            && finding.message.contains("publish nested inputs")
            && finding.message.contains("without required input `replace`")
    }));
    assert!(merged.iter().any(|finding| {
        finding.line == 24
            && finding.message.contains("publish sibling lifetime")
            && finding.message.contains("30")
    }));
    assert!(merged.iter().any(|finding| {
        finding.line == 19
            && finding.message.contains("publish sibling lifetime")
            && finding.message.contains("without required input `replace`")
    }));
    assert!(merged
        .iter()
        .all(|finding| !finding.message.contains("banned input")));
    let order = run_file("merge-keys", ".github/workflows/sequence.yml", "policy.yml");
    assert_eq!(order.len(), 2, "{order:?}");
    assert!(order.iter().all(|finding| {
        finding.line == 8
            && finding.message.contains("publish sequence")
            && finding.message.contains("without required input")
    }));
}
