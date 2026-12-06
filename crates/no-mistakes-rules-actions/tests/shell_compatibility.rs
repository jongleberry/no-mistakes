pub(crate) use no_mistakes_rules_actions::shell_compatibility::bash::analyze;
use no_mistakes_rules_actions::shell_compatibility::{
    format_finding, format_message, BASH_EMPTY_ARRAY_NOUNSET, ZSH_READONLY_PARAMETER,
};

pub(crate) fn reports(source: &str, name: &str, line: usize) {
    let result = analyze(source);
    assert!(
        result
            .findings
            .iter()
            .any(|(found, found_line)| *found == name && *found_line == line),
        "findings={:?} unanalyzable={:?}",
        result.findings,
        result.unanalyzable
    );
}

pub(crate) fn quiet(source: &str) {
    let result = analyze(source);
    assert!(
        result.findings.is_empty() && result.unanalyzable.is_empty(),
        "findings={:?} unanalyzable={:?}",
        result.findings,
        result.unanalyzable
    );
}

pub(crate) fn advises_at(source: &str, line: usize) {
    let result = analyze(source);
    assert!(
        result.findings.is_empty(),
        "findings={:?} unanalyzable={:?}",
        result.findings,
        result.unanalyzable
    );
    assert!(
        result.unanalyzable.iter().any(|(found, _)| *found == line),
        "{:?}",
        result.unanalyzable
    );
}

#[test]
fn format_helpers_build_bash_and_zsh_findings() {
    let bash_msg = format_message(true, "items");
    assert!(bash_msg.contains("`items`"));
    let finding = format_finding(BASH_EMPTY_ARRAY_NOUNSET, "a.sh", 3, "items", bash_msg);
    assert_eq!(finding.rule, BASH_EMPTY_ARRAY_NOUNSET);
    assert_eq!(finding.file, "a.sh");
    assert_eq!(finding.line, 3);
    assert_eq!(finding.target.as_deref(), Some("items"));

    let zsh_msg = format_message(false, "status");
    assert!(zsh_msg.contains("exit_status"));
    let zsh_finding = format_finding(ZSH_READONLY_PARAMETER, "b.zsh", 2, "status", zsh_msg);
    assert_eq!(zsh_finding.rule, ZSH_READONLY_PARAMETER);
}

#[path = "shell_compatibility/coverage.rs"]
mod coverage;
#[path = "shell_compatibility/edge.rs"]
mod edge;
#[path = "shell_compatibility/review.rs"]
mod review;
#[path = "shell_compatibility/review_round.rs"]
mod review_round;
#[path = "shell_compatibility/review_round_2.rs"]
mod review_round_2;
#[path = "shell_compatibility/review_round_3.rs"]
mod review_round_3;
#[path = "shell_compatibility/review_round_4.rs"]
mod review_round_4;
