use super::{RulePath, GITHUB_ACTIONS_RUNNER_POLICY};
use no_mistakes::codebase::rules::RuleFinding;

#[test]
fn paths_escape_only_runner_policy_findings() {
    let mut finding = RuleFinding {
        rule: GITHUB_ACTIONS_RUNNER_POLICY.into(),
        file: "workflow::notice\n##[group]".into(),
        line: 7,
        message: String::new(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    assert_eq!(
        RulePath(&finding).to_string(),
        r"workflow\u{3a}:notice\n\u{23}#[group]:7"
    );
    finding.rule = "other-rule".into();
    assert_eq!(
        RulePath(&finding).to_string(),
        "workflow::notice\n##[group]:7"
    );
}
