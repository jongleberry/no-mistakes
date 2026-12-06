use super::{nested_timeout_line, step_key_line};

#[test]
fn nested_timeout_line_falls_back_without_steps_or_keys() {
    assert_eq!(
        nested_timeout_line("name: ci\n", "missing", 0, "action-timeout-s"),
        1
    );
    let jobs_without_target = "jobs:\n  other:\n    steps:\n      - uses: x\nname: ci\n";
    assert_eq!(
        nested_timeout_line(jobs_without_target, "deploy", 0, "action-timeout-s"),
        1
    );
    let no_steps = "jobs:\n  deploy:\n    name: only\n";
    assert_eq!(
        nested_timeout_line(no_steps, "deploy", 0, "action-timeout-s"),
        1
    );
    let with_only = "runs:\n  using: composite\n  steps:\n    - with:\n        role: x\n";
    assert_eq!(
        nested_timeout_line(with_only, "(composite)", 0, "action-timeout-s"),
        4
    );
    let name_only =
        "jobs:\n  deploy:\n    steps:\n      - name: only\n        timeout-minutes: 2\n";
    assert_eq!(
        nested_timeout_line(name_only, "deploy", 0, "action-timeout-s"),
        4
    );
    let gapped = "jobs:\n  deploy:\n    steps:\n      - uses: x\n\n      - uses: y\n";
    assert_eq!(
        nested_timeout_line(gapped, "deploy", 0, "action-timeout-s"),
        4
    );
    assert_eq!(
        nested_timeout_line(gapped, "deploy", 1, "action-timeout-s"),
        6
    );
    assert_eq!(
        nested_timeout_line(gapped, "deploy", 8, "action-timeout-s"),
        1
    );
    assert_eq!(
        nested_timeout_line(gapped, "missing", 0, "action-timeout-s"),
        1
    );
    let ended = "jobs:\n  deploy:\n    steps:\n      - uses: x\n    env:\n      FOO: 1\n";
    assert_eq!(
        nested_timeout_line(ended, "deploy", 3, "action-timeout-s"),
        1
    );
    assert_eq!(
        step_key_line("name: ci\n", "missing", 0, "timeout-minutes"),
        1
    );
}
