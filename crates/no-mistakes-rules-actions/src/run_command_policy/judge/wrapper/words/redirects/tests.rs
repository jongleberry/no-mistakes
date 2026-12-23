use super::super::super::super::HitKind;
use super::super::super::scan;
use super::super::super::tests::check;
use crate::run_command_policy::judge::operands::bash_tree;
use crate::run_command_policy::options::tests::compile_yaml;

#[test]
fn a_redirect_before_between_or_after_the_words_drops_none_of_them() {
    check(&[
        // Launchers.
        ("exec 2>&1 x", &["x"]),
        ("command 2>/dev/null x", &["x"]),
        (">f env x", &["x"]),
        ("env >f A=1 x", &["x"]),
        ("env x >f a", &["x"]),
        ("sudo >f -u me x", &["x"]),
        ("sudo -u >f me x", &["x"]),
        ("xargs >f x <list", &["x"]),
        ("timeout >f 5 curl a", &[]),
        ("nohup timeout 5 x >f a 2>&1", &[]),
        // Shells.
        ("bash >f script.sh", &[]),
        (">f bash script.sh", &[]),
        ("bash script.sh >f a", &[]),
        ("bash >f -c 'x a'", &["x"]),
        ("bash -c >f 'x a'", &["x"]),
        ("bash -c 'x a' >f b", &["x"]),
        // `trap` and the builtins that run text.
        ("trap >f 'x a' EXIT", &["x"]),
        ("trap 'x a' >f EXIT", &["x"]),
        (">f trap 'x a' EXIT", &["x"]),
        ("trap 'timeout 5 x' EXIT >f", &[]),
        ("eval >f 'x a'", &["eval"]),
        ("source >f ./env.sh", &["source"]),
        ("mapfile >f -C x lines", &["mapfile"]),
        ("mapfile -t >f lines", &[]),
        ("unset >f name", &[]),
        // A removed function is a command again.
        ("x() { :; }\nunset >f x\nx", &["x"]),
        // Here-documents, closed descriptors, pipelines and lists.
        ("exec <<EOF x\nb\nEOF", &["x"]),
        ("exec <<EOF >f x\nb\nEOF", &["x"]),
        ("exec <<EOF 2>&1 x\nb\nEOF", &["x"]),
        ("exec <<<word x", &["x"]),
        ("exec >&- x", &["x"]),
        ("exec 3<&- x", &["x"]),
        ("timeout 5 a | exec >f x", &["x"]),
        ("timeout 5 a && exec >f x", &["x"]),
        ("! exec >f x", &["x"]),
        ("exec >f x | timeout 5 a", &["x"]),
        // Clean twins: the redirect has a target and nothing else.
        ("exec >log 2>&1", &[]),
        ("exec 3>&-", &[]),
        ("exec {fd}>log", &[]),
        ("exec {fd}>&-", &[]),
        ("timeout 5 curl a >f 2>&1", &[]),
        ("timeout 5 a | timeout 5 b >f", &[]),
        ("exec <<EOF\nb\nEOF", &[]),
        ("{ timeout 5 a; } >f", &[]),
    ]);
}

#[test]
fn except_entries_match_across_a_redirect() {
    let compiled = compile_yaml(
        "requireWrapper: { command: timeout, except: [[sudo], [git, status], [cat], [bash]] }",
    );
    let wrapper = compiled.require_wrapper.as_ref().expect("requireWrapper");
    for (script, expected) in [
        ("sudo >f x", 1),
        ("sudo >f", 0),
        ("git >out status", 0),
        (">out git status", 0),
        ("git status >out -s", 0),
        ("cat <<EOF arg\nb\nEOF", 0),
        ("git >out push", 1),
        // `bash` is excused, and `xargs` still runs outside the wrapper.
        ("xargs bash -c 'if'", 2),
    ] {
        let mut hits = Vec::new();
        scan(script, &compiled, wrapper, &Default::default(), &mut hits);
        assert_eq!(hits.len(), expected, "{script}: {hits:?}");
    }
}

#[test]
fn an_unparsed_script_leaves_its_shell_reported_and_a_lookup_is_quiet() {
    let compiled = compile_yaml("requireWrapper: { command: timeout }");
    let wrapper = compiled.require_wrapper.as_ref().expect("requireWrapper");
    for (script, expected) in [
        ("bash -c 'if'", &["bash"][..]),
        ("timeout 5 a | xargs bash -c 'if'", &["bash"]),
        ("timeout 5 bash -c 'if'", &[]),
        ("command -pv curl", &[]),
        ("command -p -V curl", &[]),
        ("command -p curl", &["curl"]),
    ] {
        let mut hits = Vec::new();
        scan(script, &compiled, wrapper, &Default::default(), &mut hits);
        let reported: Vec<_> = hits
            .iter()
            .filter_map(|hit| match &hit.kind {
                HitKind::Unwrapped { command, .. } => Some(command.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(reported, expected, "{script}");
    }
}

#[test]
fn the_words_under_a_redirect_are_collected_without_its_target() {
    for (script, expected) in [
        ("x >f a b", &["a", "b"][..]),
        ("x 2>&1 a", &["a"]),
        ("x >&- a", &["a"]),
        ("x >f 2>&1", &[]),
        ("x <<EOF a\nb\nEOF", &["a"]),
    ] {
        let tree = bash_tree(script).expect("tree");
        let statement = tree.root_node().named_child(0).expect("statement");
        let command = statement.child_by_field_name("body").expect("command");
        let found: Vec<_> = super::words(command)
            .iter()
            .map(|word| &script[word.byte_range()])
            .collect();
        assert_eq!(found, expected, "{script}");
    }
}
