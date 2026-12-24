use super::super::{output, text};
use super::{leading_command, strip_comments};

#[test]
fn tree_sitter_bash_decodes_quoted_and_escaped_lockfile_words() {
    assert!(text::command_hashes_lockfile(
        "sha256sum 'widgets #1.lock' # trailing",
        "widgets #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum \"widgets #1.lock\" # trailing",
        "widgets #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum widgets\\ #1.lock # trailing",
        "widgets #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum ./widgets\\ \\#1.lock",
        "widgets #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum $'widgets #1.lock'",
        "widgets #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum $'widgets\\'\\\\\\x #1.lock'",
        "widgets'\\\\x #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum \"widgets \\\"\\x\\\n#1.lock\"",
        "widgets \"\\x#1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum widgets' #1.lock'",
        "widgets #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum \"$DIR/widgets #1.lock\"",
        "widgets #1.lock"
    ));
    assert!(text::command_hashes_lockfile(
        "sha256sum $DIR/widgets\\ #1.lock",
        "widgets #1.lock"
    ));
    assert!(!text::command_hashes_lockfile(
        "sha256sum 'other # widgets.lock'",
        "widgets.lock"
    ));
    assert!(!text::command_hashes_lockfile(
        "sha256sum 'other # ''widgets.lock'",
        "widgets.lock"
    ));
    assert_eq!(
        output::proven_output_names(
            "echo \"digest=$(sha256sum widgets\\ #1.lock | awk '{print $1}')\" >> \"$GITHUB_OUTPUT\" # keep\n",
            "widgets #1.lock"
        ),
        vec!["digest".to_string()]
    );
}

#[test]
fn strip_comments_uses_bash_syntax_for_quotes_heredocs_and_expansions() {
    assert_eq!(
        strip_comments(
            "echo \"a \\\"#b\\\"\" c\\ #d # tail\n# comment\necho $'x # y' ${a# *}\ncat <<EOF\n# keep in heredoc\nEOF\n"
        ),
        vec![
            "echo \"a \\\"#b\\\"\" c\\ #d",
            "",
            "echo $'x # y' ${a# *}",
            "cat <<EOF",
            "# keep in heredoc",
            "EOF",
        ]
    );
    assert!(strip_comments("").is_empty());
}

#[test]
fn an_argument_keeps_its_substitutions_and_nested_quotes() {
    for (input, words) in [
        (
            r#""a=$(cut -d" " -f1)" >> x"#,
            &[r#"a=$(cut -d" " -f1)"#][..],
        ),
        ("a=$(cut -d' ' -f1) >> x", &["a=$(cut -d' ' -f1)"]),
        ("a=$(cut -d')' -f1)>>x", &["a=$(cut -d')' -f1)"]),
        ("a=$(f $(b) c) d", &["a=$(f $(b) c)", "d"]),
        ("a=`cut -c 1` d", &["a=`cut -c 1`", "d"]),
        (r#""a=`cut -d" "` it's" d"#, &[r#"a=`cut -d" "` it's"#, "d"]),
        (r#""a=\"b\" c" d"#, &[r#"a=\"b\" c"#, "d"]),
        (r#"a="b c" d"#, &[r#"a="b c""#, "d"]),
        (r"a=b\ c d", &[r"a=b\ c", "d"]),
        ("a=${b%% *} d", &["a=${b%% *}", "d"]),
        ("a=${b:0:16}>>x", &["a=${b:0:16}"]),
        ("  a é", &["a", "é"]),
        ("a=$b >> x || exit 1", &["a=$b"]),
        ("a=$b | tee x", &["a=$b"]),
        ("", &[]),
    ] {
        let line = format!("echo {input}");
        let (name, arguments) = leading_command(&line).unwrap();
        let texts: Vec<_> = arguments.iter().map(|argument| argument.text).collect();
        assert_eq!((name, texts.as_slice()), ("echo", words), "{input}");
        assert!(
            !arguments.iter().any(|argument| argument.literal),
            "{input}"
        );
    }
    let (_, arguments) = leading_command("echo 'a=$b' c").unwrap();
    let words: Vec<_> = arguments.iter().map(|a| (a.text, a.literal)).collect();
    assert_eq!(words, [("a=$b", true), ("c", false)]);
    assert!(leading_command("").is_none());
}
