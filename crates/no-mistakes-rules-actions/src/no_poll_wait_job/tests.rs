use super::loops::poll_loops;
use no_mistakes_rule_kernel::finding::RuleFinding;

fn polls() -> Vec<Vec<String>> {
    vec![vec!["gh".into(), "run".into(), "view".into()]]
}

fn lines(script: &str, skip_for: bool) -> Vec<usize> {
    poll_loops(script, &polls(), skip_for, true)
        .into_iter()
        .map(|hit| hit.line)
        .collect()
}

#[test]
fn until_condition_poll_with_sleep_body_is_reported() {
    let script = "until gh run view 123 --json status; do sleep 30; done";
    assert_eq!(lines(script, false), vec![1]);
}

#[test]
fn command_substitution_poll_in_a_while_loop_is_reported() {
    let script =
        "echo start\nwhile [ \"$(gh run view 1 -q .status)\" != completed ]; do\n  sleep 5\ndone";
    assert_eq!(lines(script, false), vec![2]);
}

#[test]
fn body_poll_in_a_for_loop_is_reported_unless_for_loops_are_ignored() {
    let script = "for i in 1 2 3; do\n  gh run view 1 || true\n  sleep 5\ndone";
    assert_eq!(lines(script, false), vec![1]);
    assert!(lines(script, true).is_empty());
}

#[test]
fn nested_loop_reports_each_loop_that_holds_both() {
    let script = "while true; do\n  until gh run view 1; do sleep 1; done\ndone";
    assert_eq!(lines(script, false), vec![2]);
}

#[test]
fn abstains_without_a_sleep_a_poll_or_a_loop() {
    assert!(lines("sleep 30\ngh run view 1", false).is_empty());
    assert!(lines("while true; do sleep 1; done", false).is_empty());
    assert!(lines("until gh run view 1; do echo wait; done", false).is_empty());
    assert!(lines("echo gh run view 1; sleep 3", false).is_empty());
}

#[test]
fn abstains_on_unbalanced_scripts_and_heredocs() {
    assert!(lines("until gh run view 1; do sleep 1", false).is_empty());
    assert!(lines("done\nuntil gh run view 1; do sleep 1; done", false).is_empty());
    let heredoc = "cat <<EOF\nuntil gh run view 1; do sleep 1; done\nEOF";
    assert!(lines(heredoc, false).is_empty());
}

#[test]
fn unconfigured_commands_are_not_reported() {
    let script = "until curl -fs https://example.invalid/ready; do sleep 2; done";
    assert!(lines(script, false).is_empty());
}

#[test]
fn loops_are_ordered_and_prefixes_do_not_hide_polls() {
    let two = "until gh run view 1; do sleep 1; done\nuntil gh run view 2; do sleep 1; done";
    assert_eq!(lines(two, false), vec![1, 2]);
    assert_eq!(
        lines("until FOO=1 gh run view 1; do sleep 1; done", false),
        vec![1]
    );
    assert_eq!(
        lines("until `gh run view 1`; do sleep 1; done", false),
        vec![1]
    );
    assert_eq!(
        lines("while s=$(gh run view 1); do sleep 1; done", false),
        vec![1]
    );
    assert!(lines("until echo gh run view 1; do sleep 1; done", false).is_empty());
}

#[test]
fn blank_poll_commands_are_rejected_when_compiled() {
    let opts = super::Options {
        poll_commands: vec!["  ".into()],
        ignore_for_loops: false,
    };
    let error = super::compile(&opts).unwrap_err();
    assert!(error.to_string().contains("must name a command"), "{error}");
}

#[test]
fn unplaceable_and_folded_scripts_still_report_a_line() {
    let polls = polls();
    let flow = "jobs: {a: {steps: [{run: \"until gh run view 1; do sleep 1; done\"}]}}\n";
    let found = check_source(".github/workflows/ci.yml", flow, &polls, false);
    assert_eq!(found.iter().map(|hit| hit.line).collect::<Vec<_>>(), [1]);
    let folded = "jobs:\n  a:\n    steps:\n      - run: >\n          until gh run view 1;\n          do sleep 1; done\n";
    let found = check_source(".github/workflows/ci.yml", folded, &polls, false);
    assert_eq!(found.len(), 1);
    assert!(found[0].line >= 4, "{}", found[0].line);
}

fn check_source(
    rel: &str,
    source: &str,
    polls: &[Vec<String>],
    skip_for: bool,
) -> Vec<RuleFinding> {
    let Some(action) = crate::script_expressions::gha_kind(rel) else {
        return Vec::new();
    };
    let source = source.trim_start_matches('\u{feff}');
    let Ok(value) = serde_yaml::from_str(source) else {
        return Vec::new();
    };
    super::runs::check_parsed(rel, source, &value, action, polls, skip_for)
}

#[test]
fn only_executed_process_substitutions_count_as_polls() {
    let script = include_str!("../../fixtures/bash-tree-adapter/poll-loop.sh");
    assert_eq!(lines(script, false), vec![1, 11]);
    assert_eq!(lines(script, true), vec![1]);
}
