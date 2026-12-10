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

#[test]
fn incomplete_diagnostics_escape_line_breaks_in_every_field() {
    use no_mistakes::codebase::check_outcome::CheckFailure;

    let failure = CheckFailure {
        consumer: "duplicate-bodies".into(),
        file: Some("first\nsecond.test.ts".into()),
        property: Some("before\nafter".into()),
        message: "parse error\nnext line".into(),
    };
    assert_eq!(
        super::incomplete_diagnostic(&failure),
        r"incomplete duplicate-bodies first\nsecond.test.ts [before\nafter]: parse error\nnext line"
    );
}
