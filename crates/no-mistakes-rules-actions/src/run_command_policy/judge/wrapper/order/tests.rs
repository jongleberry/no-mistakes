use super::{Runs, Shell};
use crate::run_command_policy::judge::tests::scan_script_with_env;
use crate::run_command_policy::judge::{EnvState, HitKind};
use crate::run_command_policy::options::tests::compile_yaml;

/// Each limit and script, and the line where the script goes over the limit.
fn check(table: &[(usize, &str, Option<usize>)]) {
    for (max, script, expected) in table {
        let compiled = compile_yaml(&format!(
            "requireWrapper: {{ command: timeout, except: [[bash]], maxPerStep: {max} }}"
        ));
        let hits = scan_script_with_env(script, &compiled, &EnvState::default());
        let lines: Vec<usize> = hits
            .iter()
            .map(|hit| match &hit.kind {
                HitKind::OverLimit { .. } => hit.line,
                other => panic!("{script}: {other:?}"),
            })
            .collect();
        let expected: Vec<usize> = expected.iter().copied().collect();
        assert_eq!(lines, expected, "{max}: {script}");
    }
}

#[test]
fn the_command_after_the_limit_is_reported() {
    let three = "timeout 1 a\ntimeout 1 b\ntimeout 1 c";
    let branches =
        "timeout 1 a\nif [ -n x ]; then\ntimeout 1 b\nelse\ntimeout 1 c\ntimeout 1 d\nfi";
    let nested = "timeout 1 a\nbash -c 'timeout 1 b\ntimeout 1 c'";
    check(&[
        (1, three, Some(2)),
        (2, three, Some(3)),
        (3, three, None),
        (2, branches, Some(6)),
        (3, branches, None),
        (2, nested, Some(2)),
        (3, nested, None),
    ]);
}

#[test]
fn a_loop_is_over_every_limit() {
    let first = "timeout 1 a\nfor x in a b; do\ntimeout 1 b\ndone";
    let list = "for x in $(timeout 1 a); do echo \"$x\"; done";
    check(&[
        (100, first, Some(3)),
        (1, list, None),
        (100, "select x in a; do timeout 1 b; done", Some(1)),
        (1, "while true; do echo x; done", None),
    ]);
}

#[test]
fn a_function_counts_where_it_is_called() {
    let twice = "f() { timeout 1 a; }\nf\nf";
    let two_bodies = "f() { :; }\nf() { timeout 1 a; timeout 1 b; }\nf";
    let recursive = "f() { timeout 1 a; f; }\nf";
    let other_shell = "f() { timeout 1 a; timeout 1 b; }\nbash -c 'timeout 1 c'";
    let in_heredoc = "f() { timeout 1 a; }\nf\ncat() { :; }\ncat <<EOF\n$(f)\nEOF";
    check(&[
        (1, twice, Some(3)),
        (2, twice, None),
        (1, two_bodies, Some(3)),
        (1, recursive, None),
        (1, other_shell, None),
        (1, in_heredoc, Some(5)),
    ]);
}

#[test]
fn an_arm_that_falls_through_adds_the_next_one() {
    let case = |end: &str| format!("case x in\na) timeout 1 a {end}\nb) timeout 1 b ;;\nesac");
    check(&[
        (1, &case(";;"), None),
        (1, &case(";&"), Some(3)),
        (1, &case(";;&"), Some(3)),
    ]);
}

#[test]
fn two_loops_in_a_row_stay_over_every_limit() {
    let repeated = |line| Runs::Repeated(Box::new(Runs::Wrapped(1, line)));
    let runs = Runs::InTurn(vec![repeated(1), repeated(2)]);
    let shell = Shell::default();
    assert_eq!(shell.count(&runs), usize::MAX);
    assert_eq!(shell.after(&runs, usize::MAX - 1), Some(1));
    assert_eq!(shell.after(&Runs::none(), 0), None);
}
