use super::Runs;
use crate::run_command_policy::judge::tests::scan_script_with_env;
use crate::run_command_policy::judge::{EnvState, HitKind};
use crate::run_command_policy::options::tests::compile_yaml;

#[derive(Debug, PartialEq)]
enum Limit {
    Within,
    /// A finding on this line.
    Over(usize),
    /// A diagnostic on this line.
    Unsure(usize),
}
use Limit::{Over, Unsure, Within};

/// Each limit and script, and what the limit gives.
fn check(table: &[(usize, &str, Limit)]) {
    for (max, script, expected) in table {
        let compiled = compile_yaml(&format!(
            "requireWrapper: {{ command: timeout, except: [[bash], [xargs], [make]], maxPerStep: {max} }}"
        ));
        let hits = scan_script_with_env(script, &compiled, &EnvState::default());
        let limit = match &hits[..] {
            [] => Within,
            [hit] => match hit.kind {
                HitKind::OverLimit { certain: true, .. } => Over(hit.line),
                HitKind::OverLimit { certain: false, .. } => Unsure(hit.line),
                _ => panic!("{script}: {hit:?}"),
            },
            _ => panic!("{script}: {hits:?}"),
        };
        assert_eq!(limit, *expected, "{max}: {script}");
    }
}

#[test]
fn the_command_after_the_limit_is_reported() {
    let three = "timeout 1 a\ntimeout 1 b\ntimeout 1 c";
    let branches =
        "timeout 1 a\nif [ -n x ]; then\ntimeout 1 b\nelse\ntimeout 1 c\ntimeout 1 d\nfi";
    let nested = "timeout 1 a\nbash -c 'timeout 1 b\ntimeout 1 c'";
    check(&[
        (1, three, Over(2)),
        (2, three, Over(3)),
        (3, three, Within),
        (2, branches, Over(6)),
        (3, branches, Within),
        (2, nested, Over(3)),
        (3, nested, Within),
    ]);
}

#[test]
fn nothing_after_an_exit_adds_to_what_was_before_it() {
    let early = "if [ -z \"$X\" ]; then\ntimeout 1 a\nexit 0\nfi\ntimeout 1 b";
    let larger = "if [ -z \"$X\" ]; then\ntimeout 1 a\ntimeout 1 b\nexit\nfi\ntimeout 1 c";
    let guard = "[ -n \"$X\" ] || exit 1\n[ -n \"$Y\" ] || exit 1\ntimeout 1 a\ntimeout 1 b";
    let failed = "timeout 1 a || exit 1\ntimeout 1 b || { echo no; exit 1; }";
    let function =
        "die() { echo no; exit 1; }\n[ -n \"$X\" ] && { timeout 1 a; die; }\ntimeout 1 b";
    check(&[
        (1, early, Within),
        (1, larger, Over(3)),
        (2, larger, Within),
        (1, guard, Over(4)),
        (1, failed, Over(2)),
        (1, function, Within),
        (1, "timeout 1 a\nexit\ntimeout 1 b", Within),
        (1, "exec timeout 1 a\ntimeout 1 b", Within),
        (1, "exec >log\ntimeout 1 a\ntimeout 1 b", Over(3)),
        // Only the subshell ends.
        (1, "(timeout 1 a; exit)\ntimeout 1 b", Over(2)),
        (1, "x=$(timeout 1 a; exit)\ntimeout 1 b", Over(2)),
        (1, "make <<EOF || exit 1\nx\nEOF\ntimeout 1 a", Within),
    ]);
}

#[test]
fn jobs_run_beside_the_shell_until_it_waits() {
    let jobs = "timeout 1 a &\ntimeout 1 b &\nwait";
    let after = format!("{jobs}\ntimeout 1 c");
    let some = "timeout 1 a &\njob=$!\ntimeout 1 b\nwait \"$job\"";
    let some_after = "timeout 1 a &\nwait $!\ntimeout 1 b";
    check(&[
        (1, jobs, Within),
        (1, &after, Over(4)),
        (2, &after, Within),
        (1, some, Within),
        (1, some_after, Unsure(3)),
        (1, "timeout 1 a &\ntimeout 1 b\ntimeout 1 c", Over(3)),
        (1, "timeout 1 a &\nwait; timeout 1 b", Over(2)),
        (1, "timeout 1 a && timeout 1 b &\nwait", Over(1)),
        (1, "for x in 1 2 3; do timeout 1 a & done; wait", Within),
        (1, "for x in *; do timeout 1 a & done; wait", Within),
        (1, "for x in *; do timeout 1 a & wait; done", Unsure(1)),
        (
            1,
            "if [ -n \"$X\" ]; then timeout 1 a & fi\ntimeout 1 b",
            Within,
        ),
    ]);
}

#[test]
fn a_literal_list_counts_by_its_length() {
    let of = |list: &str| format!("for x in {list}; do\ntimeout 1 a \"$x\"\ndone");
    check(&[
        (2, &of("a b"), Within),
        (1, &of("a b"), Over(2)),
        (3, &of("'a b' \"c\" $'d' e\"f\""), Over(2)),
        (4, &of("'a b' \"c\" $'d' e\"f\""), Within),
        (2, &of("\"$A\" \"$B\""), Within),
        (2, &of("\"@scope/a\" \"@scope/b\""), Within),
        (5, &of("{1..5}"), Within),
        (4, &of("{5..1}"), Over(2)),
        (9, &of("*.txt"), Unsure(2)),
        (9, &of("$LIST"), Unsure(2)),
        (9, &of("\"$@\""), Unsure(2)),
        (9, &of("{a,b}"), Unsure(2)),
        (9, &of("a${X}"), Unsure(2)),
        (9, &of("\"${{ inputs.names }}\""), Unsure(2)),
        (9, &of("{1..100000}"), Unsure(2)),
        (
            4,
            "for x in a b; do for y in a b; do timeout 1 c; done; done",
            Within,
        ),
        (
            3,
            "for x in a b; do for y in a b; do timeout 1 c; done; done",
            Over(1),
        ),
        (1, "for x in $(timeout 1 a); do echo \"$x\"; done", Within),
    ]);
}

#[test]
fn a_loop_can_end_before_its_list() {
    let body = |body: &str| format!("for x in a b c; do\n{body}\ndone");
    check(&[
        (1, &body("timeout 1 a; break"), Within),
        (1, &body("timeout 1 a; continue; timeout 1 b"), Over(2)),
        (3, &body("timeout 1 a; continue; timeout 1 b"), Within),
        (2, &body("timeout 1 a || exit 1"), Over(2)),
        (3, &body("timeout 1 a && break"), Within),
        (
            1,
            &body("[ -d \"$x\" ] || continue; timeout 1 a"),
            Unsure(2),
        ),
        (3, &body("return; timeout 1 a"), Within),
        // Bash starts one command here.
        (
            1,
            &body("for y in 1 2; do timeout 1 a; break 2; done"),
            Within,
        ),
        (
            1,
            &body("for y in 1 2; do timeout 1 a; break \"$n\"; done"),
            Unsure(2),
        ),
        (
            1,
            &body("for y in 1 2; do timeout 1 a; continue 2; done; exit"),
            Over(2),
        ),
        // It does nothing in a subshell or function without a loop.
        (1, &body("(break; timeout 1 a); exit"), Within),
        (
            1,
            "f() { break; timeout 1 a; }\nfor x in 1 2; do f; done",
            Over(2),
        ),
    ]);
}

#[test]
fn an_unknown_number_of_rounds_is_not_a_finding() {
    let after = "timeout 1 a\nfor x in *; do\ntimeout 1 b\ndone";
    check(&[
        (100, after, Unsure(3)),
        (1, "until timeout 1 a; do read -r -t 1; done", Unsure(1)),
        (
            1,
            "for ((i = 0; i < 3; i++)); do timeout 1 a; done",
            Unsure(1),
        ),
        (100, "select x in a; do timeout 1 b; done", Unsure(1)),
        (1, "timeout 1 a | xargs timeout 1 b", Unsure(1)),
        (1, "while true; do echo x; done\ntimeout 1 a", Within),
        (1, "while true; do timeout 1 a; exit; done", Within),
        (
            1,
            "while read -r x; do timeout 1 a; timeout 1 b; done",
            Over(1),
        ),
    ]);
}

#[test]
fn conditions_that_may_exclude_each_other_are_not_a_finding() {
    let twice =
        "if [ \"$X\" = a ]; then\ntimeout 1 a\nfi\nif [ \"$X\" != a ]; then\ntimeout 1 b\nfi";
    let lists = "[ \"$X\" = a ] && timeout 1 a\n[ \"$X\" = a ] || timeout 1 b";
    let flag = "[ -n \"$X\" ] && { timeout 1 a; done=1; }\n[ -n \"$done\" ] || timeout 1 b";
    let both = "if [ \"$X\" = a ]; then\ntimeout 1 a\nfi\nif [ -n \"$Y\" ]; then\ntimeout 1 b\nelse\ntimeout 1 c\nfi";
    let called = "f() { case \"$X\" in a) timeout 1 a ;; b) timeout 1 a; timeout 1 b ;; esac; }\nif [ \"$X\" = a ]; then f; fi";
    let same = "f() { case \"$X\" in a) timeout 1 a ;; b) timeout 1 a; timeout 1 b ;; esac; }\nf";
    let shell = "[ -n \"$X\" ] && timeout 1 a\nbash -c '[ -n \"$X\" ] || timeout 1 b'";
    check(&[
        (1, twice, Unsure(5)),
        (2, twice, Within),
        (1, lists, Unsure(2)),
        (1, flag, Unsure(2)),
        // `a` is optional, so `b` may be the first one.
        (1, both, Unsure(5)),
        (1, shell, Unsure(2)),
        // The values of variables are not read, so the arm for `b` counts.
        (1, called, Over(2)),
        (1, same, Over(2)),
        (1, "[ -n \"$X\" ] && timeout 1 a\ntimeout 1 b", Unsure(2)),
        (
            1,
            "[ -n \"$X\" ] && [ -n \"$Y\" ] && timeout 1 a && timeout 1 b",
            Over(1),
        ),
        (1, "cd x && timeout 1 a\ncd y && timeout 1 b", Unsure(2)),
        (
            1,
            "[ -f x ] && make && timeout 1 a || timeout 1 b",
            Unsure(1),
        ),
        (1, "if ! timeout 1 a; then exit 1; fi\ntimeout 1 b", Over(2)),
        (
            1,
            "if [ -f x ]; then exit; elif [ -f y ]; then timeout 1 a; else timeout 1 b; fi",
            Within,
        ),
    ]);
}

#[test]
fn a_function_counts_where_it_is_called() {
    let twice = "f() { timeout 1 a; }\nf\nf";
    let recursive = "f() { timeout 1 a; f; }\nf";
    let other_shell = "f() { timeout 1 a; timeout 1 b; }\nbash -c 'timeout 1 c'";
    let in_heredoc = "f() { timeout 1 a; }\nf\ncat() { :; }\ncat <<EOF\n$(f)\nEOF";
    let returns = "f() { timeout 1 a && return; timeout 1 b; }\nf";
    let early = "f() { [ -n \"$1\" ] || return; timeout 1 a; }\nf\nf x";
    let run = "run() { timeout 1 \"$@\"; }\nrun a && run b";
    check(&[
        (1, twice, Over(3)),
        (2, twice, Within),
        (9, recursive, Unsure(2)),
        (1, other_shell, Within),
        (1, in_heredoc, Over(5)),
        (1, returns, Over(2)),
        (1, early, Unsure(3)),
        (1, run, Over(2)),
    ]);
}

#[test]
fn a_function_that_calls_itself_has_any_number() {
    let retry = "retry() {\ntimeout 1 a && return 0\nretry\n}";
    let once = "wait_ready() { if timeout 1 a; then return 0; fi; wait_ready; }";
    let last = "f() { [ -n \"$1\" ] && f; timeout 1 a; }";
    check(&[
        (9, &format!("{retry}\nretry"), Unsure(5)),
        (9, &format!("{retry}\nretry || exit 1"), Unsure(5)),
        (
            9,
            &format!("{once}\nif ! wait_ready; then exit 1; fi"),
            Unsure(2),
        ),
        (9, &format!("{last}\nf x"), Unsure(2)),
        (
            9,
            "f() { timeout 1 a; g; }\ng() { f; }\nf || exit 1",
            Unsure(3),
        ),
        // It starts nothing, however often it runs.
        (1, "f() { echo x; f; }\nf\ntimeout 1 a", Within),
    ]);
}

#[test]
fn two_functions_with_one_name_are_not_a_finding() {
    let two = "f() { timeout 1 a; }\nf\nf() { timeout 1 a; timeout 1 b; }";
    check(&[(1, two, Unsure(2)), (2, two, Within)]);
}

#[test]
fn either_or_in_one_list_is_not_a_finding() {
    let web = "[ \"$X\" = web ] && timeout 1 a";
    let app = "[ \"$X\" = app ] && timeout 1 b";
    let grouped = format!("{web} || {{ {app}; }}");
    let branch = format!("{web} || if [ \"$X\" = app ]; then timeout 1 b; fi");
    check(&[
        (1, &format!("{web} || {app}"), Unsure(1)),
        (1, &grouped, Unsure(1)),
        (1, &branch, Unsure(1)),
        (2, &grouped, Within),
        (1, "timeout 1 a && timeout 1 b", Over(1)),
        (1, "timeout 1 a || timeout 1 b", Over(1)),
    ]);
}

#[test]
fn one_arm_of_a_case_runs() {
    let case = |end: &str| format!("case x in\na) timeout 1 a {end}\nb) timeout 1 b ;;\nesac");
    let every = "case x in\na) timeout 1 a ;;\n*) timeout 1 b ;;\nesac";
    let after = format!("[ -n \"$X\" ] && timeout 1 c\n{every}");
    let some = format!("[ -n \"$X\" ] && timeout 1 c\n{}", case(";;"));
    check(&[
        (1, &case(";;"), Within),
        (1, &after, Unsure(3)),
        (1, &some, Unsure(3)),
        // The next arm runs too, after this one or alone.
        (1, &case(";&"), Unsure(3)),
        (1, &case(";;&"), Unsure(3)),
        (2, &case(";&"), Within),
        // `;;&` can pass an arm by and still reach a later one.
        (
            1,
            "case $x in\na*) timeout 1 a ;;&\nb) echo ;;\n*) timeout 1 c ;;\nesac",
            Unsure(4),
        ),
    ]);
}

#[test]
fn a_trap_adds_where_it_surely_runs() {
    let trap = |on: &str| format!("trap 'timeout 1 a' {on}\ntimeout 1 b");
    let job = format!("{} &", trap("EXIT"));
    check(&[
        (1, &trap("EXIT"), Over(2)),
        (1, &trap("INT TERM"), Unsure(2)),
        (1, &format!("trap ':' EXIT\n{}", trap("EXIT")), Unsure(3)),
        (1, &job, Unsure(2)),
    ]);
    // Set more than once, or skipped by `exec`: never certain.
    let set = "trap 'timeout 1 c' EXIT";
    check(&[
        (1, &format!("for d in a b; do {set}; done"), Unsure(1)),
        (1, &format!("s() {{ {set}; }}\ns\ns"), Unsure(3)),
        (1, &format!("{set}\nexec timeout 1 serve"), Unsure(2)),
    ]);
}

#[test]
fn a_here_document_body_runs_before_either_side() {
    let body = |after: &str| format!("read x <<EOF {after}\n$(timeout 1 a)\nEOF\ntimeout 1 b");
    check(&[
        (1, &body("|| exit 1"), Over(4)),
        (1, &body("&& echo ok"), Over(4)),
        (2, &body("|| exit 1"), Within),
    ]);
}

#[test]
fn a_script_that_does_not_parse_is_not_counted() {
    let compiled =
        compile_yaml("requireWrapper: { command: timeout, except: [[bash]], maxPerStep: 1 }");
    for script in [
        "timeout 1 a\ntimeout 1 b\nif x",
        "timeout 1 a\nbash -c 'timeout 1 b\nif x'",
        "timeout 1 a\ntimeout 1 b\ncase x in a) timeout 1 c ;&\nesac",
    ] {
        let hits = scan_script_with_env(script, &compiled, &EnvState::default());
        let limit = |kind: &HitKind| matches!(kind, HitKind::OverLimit { .. });
        assert!(!hits.is_empty(), "{script}");
        assert!(
            !hits.iter().any(|hit| limit(&hit.kind)),
            "{script}: {hits:?}"
        );
    }
}

#[test]
fn functions_that_call_each_other_stay_quick() {
    let mut script = "f0() { timeout 1 a; }\n".to_string();
    for index in 1..40 {
        let last = index - 1;
        script += &format!("f{index}() {{ f{last}; f{last}; }}\n");
    }
    script += "f39";
    let quiet = script.replacen("timeout 1 a", "echo", 1);
    check(&[
        (1, &script, Over(41)),
        (1000, &script, Over(41)),
        // Too many calls to walk, so nothing is claimed.
        (1, &quiet, Unsure(41)),
    ]);
}

#[test]
fn a_wrapped_condition_passes_or_fails_in_every_round() {
    let list = |body: &str| format!("for x in 1 2 3; do\n{body}\ndone");
    let retry = list("if timeout 1 a; then\nbreak\nfi\nread -r -t 5");
    let twice = |guard: &str| format!("main() {{\n{guard}\n{guard}\n}}\nmain");
    let elif = "if [ -f x ]; then exit; elif timeout 1 a; then break; fi";
    let mixed = "if timeout 1 a; [ \"$x\" = 1 ]; then break; fi";
    let kind = "if [ \"$(timeout 1 a)\" = b ]; then\ntimeout 1 b\nfi";
    let failed =
        "if timeout 1 a; then\ntimeout 1 b\nelse\nfailed=1\nfi\n[ -n \"$failed\" ] && timeout 1 c";
    let round = format!("{retry}\n[ \"$x\" = 1 ] && timeout 1 b");
    let other = format!("{kind}\nif [ \"$(timeout 1 a)\" != b ]; then\ntimeout 1 b\nfi");
    check(&[
        (2, &retry, Over(2)),
        (3, &retry, Within),
        (2, &list("timeout 1 a && break"), Over(2)),
        (1, &list("if ! timeout 1 a; then exit 1; fi"), Over(2)),
        (1, &list("timeout 1 a || exit 1"), Over(2)),
        (1, &twice("if ! timeout 1 a; then return 1; fi"), Over(5)),
        (1, &twice("timeout 1 a || return 1"), Over(5)),
        (2, failed, Unsure(6)),
        (2, &round, Over(2)),
        (3, &round, Unsure(7)),
        (1, &list(elif), Over(2)),
        // The values of variables are not read, so no round ends here.
        (2, &list(mixed), Over(2)),
        (3, &other, Unsure(5)),
    ]);
}

#[test]
fn a_named_descriptor_does_not_end_the_script() {
    check(&[
        (1, "exec 9>file\ntimeout 1 a\ntimeout 1 b", Over(3)),
        (1, "exec {lock}>file\ntimeout 1 a\ntimeout 1 b", Over(3)),
    ]);
}

#[test]
fn parts_that_do_nothing_are_left_out() {
    let runs = Runs::in_turn(vec![Runs::none(), Runs::Wrapped(1), Runs::none()]);
    assert!(matches!(runs, Runs::Wrapped(1)));
}
