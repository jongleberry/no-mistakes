use super::split_arg;

#[test]
fn an_argument_keeps_its_substitutions_and_nested_quotes() {
    for (input, text, rest) in [
        (
            r#""a=$(cut -d" " -f1)" >> x"#,
            r#"a=$(cut -d" " -f1)"#,
            " >> x",
        ),
        ("a=$(cut -d' ' -f1) >> x", "a=$(cut -d' ' -f1)", " >> x"),
        ("a=$(cut -d')' -f1)>>x", "a=$(cut -d')' -f1)", ">>x"),
        ("a=$(f (b) c) d", "a=$(f (b) c)", " d"),
        ("a=`cut -c 1` d", "a=`cut -c 1`", " d"),
        (r#""a=`cut -d" "` it's" d"#, r#"a=`cut -d" "` it's"#, " d"),
        (r#""a=\"b\" c" d"#, r#"a=\"b\" c"#, " d"),
        (r#"a="b c" d"#, r#"a="b c""#, " d"),
        (r"a=b\ c d", r"a=b\ c", " d"),
        ("  a é", "a", " é"),
        ("", "", ""),
    ] {
        let arg = split_arg(input);
        assert_eq!((arg.text, arg.rest), (text, rest), "{input}");
        assert!(!arg.literal, "{input}");
    }
    let arg = split_arg("'a=$b' c");
    assert_eq!((arg.text, arg.literal, arg.rest), ("a=$b", true, " c"));
}

#[test]
fn an_unclosed_argument_runs_to_the_end() {
    for (input, text) in [
        ("'a b", "a b"),
        ("\"a b", "a b"),
        ("a=$(b c", "a=$(b c"),
        ("a=`b c", "a=`b c"),
        ("a=\"b c", "a=\"b c"),
        ("a\\", "a\\"),
    ] {
        let arg = split_arg(input);
        assert_eq!((arg.text, arg.rest), (text, ""), "{input}");
    }
}
