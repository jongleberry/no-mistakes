use super::super::{EnvState, Hit, HitKind};
use super::scan;
use crate::run_command_policy::options::tests::compile_yaml;

/// Each script, and the commands reported when every shell is in `except`.
pub(super) fn check(table: &[(&str, &[&str])]) {
    let compiled = compile_yaml(
        "requireWrapper: { command: timeout, except: [[bash], [sh], [zsh], [dash], [ksh]] }",
    );
    let wrapper = compiled.require_wrapper.as_ref().expect("requireWrapper");
    for (script, expected) in table {
        let mut hits: Vec<Hit> = Vec::new();
        scan(script, &compiled, wrapper, &EnvState::default(), &mut hits);
        let reported: Vec<_> = hits
            .iter()
            .map(|hit| match &hit.kind {
                HitKind::Unwrapped { command, .. } => command.as_str(),
                other => panic!("{script}: {other:?}"),
            })
            .collect();
        assert_eq!(reported, *expected, "{script}");
    }
}

#[test]
fn a_shell_script_is_found_after_its_options_or_the_shell_is_reported() {
    check(&[
        ("bash -eo pipefail -c 'curl x'", &["curl"]),
        ("bash -euo pipefail -c 'curl x'", &["curl"]),
        ("bash -oe pipefail -c 'curl x'", &["curl"]),
        ("bash +o posix -c 'curl x'", &["curl"]),
        ("bash -co pipefail 'curl x'", &["curl"]),
        ("bash -O extglob -c 'curl x'", &["curl"]),
        ("bash --noprofile --norc -c 'curl x'", &["curl"]),
        ("bash --rcfile rc -c 'curl x'", &["curl"]),
        ("bash --init-file rc -c 'curl x'", &["curl"]),
        ("bash -c -- 'curl x'", &["curl"]),
        ("sh -euc 'curl x'", &["curl"]),
        ("dash -c 'curl x'", &["curl"]),
        ("ksh -c 'curl x'", &["curl"]),
        // Commands that cannot be read are never excused.
        ("bash <<'EOF'\ncurl x\nEOF", &["bash"]),
        ("bash -s", &["bash"]),
        ("bash -s -- production", &["bash"]),
        ("bash -eo pipefail", &["bash"]),
        ("bash", &["bash"]),
        ("timeout 5 curl x | bash", &["bash"]),
        ("bash -c \"$SCRIPT\"", &["bash"]),
        ("bash $FLAGS 'curl x'", &["bash"]),
        ("bash --unknown -c 'curl x'", &["bash"]),
        ("bash -c", &["bash"]),
        // A file, or no script at all, is what `except` may excuse.
        ("bash build.sh", &[]),
        ("bash -eu build.sh --fast", &[]),
        ("bash \"$DIR/build.sh\" --fast", &[]),
        ("bash \"$SCRIPT\"", &[]),
        ("bash --version", &[]),
        ("bash -euo pipefail -c 'timeout 5 curl x'", &[]),
    ]);
}

#[test]
fn a_literal_script_is_read_after_bash_unescaping() {
    check(&[
        (r#"trap "echo \"x\"; rm -f lock" EXIT"#, &["rm"]),
        (r#"bash -c "echo \"x\"; rm -f lock""#, &["rm"]),
        (r#"sh -c "echo \$HOME; rm x""#, &["rm"]),
        (r#"bash -c 'echo "a b"; rm x'"#, &["rm"]),
        (r#"bash -c 'timeout 5 ls; '"rm x""#, &["rm"]),
        (r#"bash -c "timeout 5 rm \"a b\"""#, &[]),
        (r#"trap "timeout 5 rm \"a b\"" EXIT"#, &[]),
        // Not readable, so reported rather than cut short.
        (r#"bash -c "echo \"x\" $X; rm y""#, &["bash"]),
        (r#"bash -c $'rm x'"#, &["bash"]),
        (r#"trap $'rm x' EXIT"#, &["trap"]),
        (r#"trap "echo \"x\" $X; rm y" EXIT"#, &["trap"]),
    ]);
}

#[test]
fn a_quoted_launcher_word_with_an_expansion_is_still_an_option_or_assignment() {
    check(&[
        (r#"sudo env "PATH=$PATH" timeout 5 make"#, &[]),
        (r#"env "FOO=$BAR" timeout 5 x"#, &[]),
        (r#"sudo "--user=$u" timeout 5 x"#, &[]),
        (r#"sudo "-u$u" timeout 5 x"#, &[]),
        (r#"sudo -u "$u" timeout 5 x"#, &[]),
        (r#"env "--chdir=$d" timeout 5 x"#, &[]),
        (r#"env "PATH=$PATH" make"#, &["make"]),
        (r#"sudo env "$CMD""#, &[r#""$CMD""#]),
    ]);
}

#[test]
fn trap_actions_see_later_functions_and_time_takes_assignments() {
    let defined = "trap 'cleanup; exit 1' EXIT\ncleanup() { timeout 5 rm x; }";
    let branch = "trap 'cleanup; exit 1' EXIT\nif [ -n x ]; then cleanup() { :; }; fi";
    check(&[
        (defined, &[]),
        ("trap 'cleanup; exit 1' EXIT", &["cleanup"]),
        (branch, &["cleanup"]),
        ("time FOO=1 timeout 5 make", &[]),
        ("time FOO=1 make", &["make"]),
    ]);
}
