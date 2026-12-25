use crate::download_integrity::words::{self, Parse};

fn command_words(parsed: &Parse) -> Vec<Vec<String>> {
    parsed
        .commands
        .iter()
        .map(|cmd| cmd.words.iter().map(|w| w.text.clone()).collect())
        .collect()
}

fn substitution_bodies(parsed: &Parse) -> Vec<(usize, String)> {
    parsed
        .substitutions
        .iter()
        .map(|(line, _, body)| (*line, body.clone()))
        .collect()
}

#[test]
fn plain_subshell_and_nested_forms_match_expected_commands() {
    let subshell = super::parse_ordered("(cd dist && cargo insta accept)", true, false);
    assert_eq!(
        command_words(&subshell),
        vec![vec!["cd", "dist"], vec!["cargo", "insta", "accept"]]
    );

    let subshell_flag = super::parse_ordered("(cargo insta test --accept)", true, false);
    assert_eq!(
        command_words(&subshell_flag),
        vec![vec!["cargo", "insta", "test", "--accept"]]
    );

    let backtick = super::parse_ordered("echo `cargo insta accept`", true, false);
    assert_eq!(
        command_words(&backtick),
        vec![vec!["echo", "`cargo insta accept`"]]
    );
    assert_eq!(
        substitution_bodies(&backtick),
        vec![(1, "cargo insta accept".to_owned())]
    );

    let heredoc_quoted = super::parse_ordered(
        "cat <<'EOF'\n$(cargo insta test --accept)\nEOF\n",
        true,
        false,
    );
    assert!(
        heredoc_quoted.substitutions.is_empty(),
        "{:?}",
        heredoc_quoted.substitutions
    );

    let heredoc_unquoted = super::parse_ordered(
        "cat <<EOF\n$(cargo insta test --accept)\nEOF\n",
        true,
        false,
    );
    assert_eq!(
        substitution_bodies(&heredoc_unquoted),
        vec![(2, "cargo insta test --accept".to_owned())]
    );

    let heredoc_tabs = super::parse_ordered(
        "cat <<-EOF\n\t$(cargo insta test --accept)\n\tEOF\n",
        true,
        false,
    );
    assert_eq!(
        substitution_bodies(&heredoc_tabs),
        vec![(2, "cargo insta test --accept".to_owned())]
    );

    let escaped = super::parse_ordered(
        r#"sh -c "echo \"$X\" && cargo insta test --accept""#,
        true,
        false,
    );
    let script_word = &escaped.commands[0].words[2];
    assert!(script_word.holds_escaped_quotes());
    assert!(script_word.script_commands_are_written());
    assert_eq!(
        script_word.script(),
        r#"echo "$X" && cargo insta test --accept"#
    );

    let syntax_error = super::parse_ordered("echo \"$(cargo insta accept", true, false);
    assert!(syntax_error.unterminated_substitution);

    let unclosed_expr = super::parse_ordered("echo ${{ vars.UNCLOSED", true, false);
    assert_eq!(
        command_words(&unclosed_expr),
        command_words(&words::parse_ordered("echo ${{ vars.UNCLOSED", true, false))
    );

    let export_sub = super::parse_ordered("export X=$(cargo insta accept)", true, false);
    assert_eq!(
        substitution_bodies(&export_sub),
        vec![(1, "cargo insta accept".to_owned())]
    );

    let export_quoted = super::parse_ordered(r#"export X="$(cargo insta accept)""#, true, false);
    assert_eq!(
        substitution_bodies(&export_quoted),
        vec![(1, "cargo insta accept".to_owned())]
    );

    let case_pat = super::parse_ordered(
        "case \"$MODE\" in $(cargo insta accept)) echo ok ;; esac",
        true,
        false,
    );
    assert_eq!(
        substitution_bodies(&case_pat),
        vec![(1, "cargo insta accept".to_owned())]
    );
}

const REDIRECTS_FIXTURE: &str = include_str!("../../../../fixtures/bash-tree-adapter/redirects.sh");
const LEADING_REDIRECTS_FIXTURE: &str =
    include_str!("../../../../fixtures/bash-tree-adapter/leading-redirects.sh");

#[test]
fn redirect_positions_match_legacy_substitution_bodies() {
    assert!(super::parse_tree(REDIRECTS_FIXTURE).is_some());
    let old = words::parse_ordered(REDIRECTS_FIXTURE, true, false);
    let new = super::parse_ordered(REDIRECTS_FIXTURE, true, false);
    assert_eq!(substitution_bodies(&new), substitution_bodies(&old));
    assert_eq!(
        substitution_bodies(&new),
        vec![
            (1, "cargo insta accept".to_owned()),
            (2, "cargo insta accept".to_owned()),
            (3, "cargo insta accept".to_owned()),
            (4, "cargo insta accept".to_owned()),
            (5, "echo out".to_owned()),
            (6, "echo in".to_owned()),
            (8, "echo body".to_owned()),
        ]
    );
}

#[test]
fn leading_redirects_preserve_command_words() {
    assert!(super::parse_tree(LEADING_REDIRECTS_FIXTURE).is_some());
    let parsed = super::parse_ordered(LEADING_REDIRECTS_FIXTURE, true, false);
    assert_eq!(
        command_words(&parsed),
        vec![
            vec!["cargo", "insta", "accept"],
            vec!["cargo", "insta", "test", "--accept"],
            vec!["cargo", "insta", "accept"],
        ]
    );
}

const CONTROL_FLOW_FIXTURE: &str =
    include_str!("../../../../fixtures/bash-tree-adapter/control-flow.sh");
const WORD_FORMS_FIXTURE: &str =
    include_str!("../../../../fixtures/bash-tree-adapter/word-forms.sh");
const UNCLOSED_HEREDOC_FIXTURE: &str =
    include_str!("../../../../fixtures/bash-tree-adapter/unclosed-heredoc-sub.sh");

#[test]
fn saved_control_flow_fixture_walks_ordinary_bash_nodes() {
    assert!(super::parse_tree(CONTROL_FLOW_FIXTURE).is_some());
    let parsed = super::parse_ordered(CONTROL_FLOW_FIXTURE, true, false);
    assert_eq!(
        command_words(&parsed),
        vec![
            vec!["echo", "hi"],
            vec!["cargo", "insta", "accept"],
            vec!["echo", "ok"],
            vec!["for", "x", "in", "a", "b"],
            vec!["echo", "$x"],
            vec!["select", "x", "in", "a", "b"],
            vec!["echo", "$x"],
            vec!["for"],
            vec!["echo", "$i"],
            vec!["echo", "hi"],
            vec!["cat"],
            vec!["false"],
            vec!["echo", "hi"],
            vec!["read", "-r", "line"],
            vec!["echo", "$line"],
        ]
    );
    assert!(parsed.commands[0].pipeline && parsed.commands[0].pipes_to_next);
    assert!(parsed.commands[1].pipeline && !parsed.commands[1].pipes_to_next);
    assert_eq!(parsed.heredoc_ranges.len(), 1);
    assert_eq!(parsed.process_substitutions.len(), 1);
    assert_eq!(
        substitution_bodies(&parsed),
        vec![
            (5, "echo 0".to_owned()),
            (6, "echo out".to_owned()),
            (8, "echo body".to_owned()),
            (11, "echo out".to_owned()),
            (12, "echo 1".to_owned()),
            (13, "echo a".to_owned()),
        ]
    );
}

#[test]
fn saved_word_forms_and_unclosed_heredoc_fixtures() {
    let masked =
        crate::docker_build_secrets::secret_expr::mask_github_expressions(WORD_FORMS_FIXTURE)
            .expect("closed expressions");
    assert!(super::parse_tree(&masked).is_some());
    let forms = super::parse_ordered(WORD_FORMS_FIXTURE, true, false);
    assert_eq!(
        command_words(&forms),
        vec![
            vec!["cat", "<(echo a)", ">(cat)"],
            vec!["echo", r"`printf '%s' \$a \`b\` \\c \d`"],
            vec!["echo", r"it's\ok", "${{ vars.A }}"],
            vec!["echo", "${FOO:-bar}"],
            vec!["echo", "$((1 + 2))", "$((3 + 4))"],
            vec!["cat"],
        ]
    );
    assert_eq!(forms.process_substitutions.len(), 2);
    assert!(forms.commands[3].dynamic);
    assert!(forms.commands[4].dynamic);
    assert!(forms.commands[4].words[1].expansion_may_split);
    assert_eq!(
        forms.commands[4].words[2].quoted_expansion,
        Some((0, "$((3 + 4))".len()))
    );
    assert_eq!(forms.heredoc_ranges.len(), 1);
    assert_eq!(
        substitution_bodies(&forms),
        vec![
            (1, "echo a".to_owned()),
            (1, "cat".to_owned()),
            (2, r"printf '%s' $a `b` \c \d".to_owned()),
            (6, "echo out".to_owned()),
            (7, "echo body".to_owned()),
        ]
    );

    assert!(super::parse_tree(UNCLOSED_HEREDOC_FIXTURE).is_some());
    let unread = super::parse_ordered(UNCLOSED_HEREDOC_FIXTURE, true, false);
    assert_eq!(command_words(&unread), vec![vec!["cat"]]);
    assert_eq!(unread.heredoc_ranges.len(), 1);
    assert_eq!(unread.unread_heredoc_substitution, Some(2));

    let piped = super::parse_ordered("cat <<'EOF' | bash\ncargo insta accept\nEOF\n", true, false);
    assert_eq!(command_words(&piped), vec![vec!["cat"], vec!["bash"]]);
    assert!(piped.commands[0].pipeline && piped.commands[0].pipes_to_next);
    assert!(piped.commands[1].pipeline && !piped.commands[1].pipes_to_next);
}
