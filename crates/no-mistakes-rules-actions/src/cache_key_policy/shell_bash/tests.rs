use super::super::{output, text};
use super::strip_comments;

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
