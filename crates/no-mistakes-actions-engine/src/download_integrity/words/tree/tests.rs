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

const REDIRECTS_FIXTURE: &str = include_str!(
    "../../../../../no-mistakes-rules-actions/fixtures/bash-tree-adapter/redirects.sh"
);
const LEADING_REDIRECTS_FIXTURE: &str = include_str!(
    "../../../../../no-mistakes-rules-actions/fixtures/bash-tree-adapter/leading-redirects.sh"
);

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
            vec!["FOO=1", "cargo", "insta", "accept"],
        ]
    );
}

const CONTROL_FLOW_FIXTURE: &str = include_str!(
    "../../../../../no-mistakes-rules-actions/fixtures/bash-tree-adapter/control-flow.sh"
);
const WORD_FORMS_FIXTURE: &str = include_str!(
    "../../../../../no-mistakes-rules-actions/fixtures/bash-tree-adapter/word-forms.sh"
);
const UNCLOSED_HEREDOC_FIXTURE: &str = include_str!(
    "../../../../../no-mistakes-rules-actions/fixtures/bash-tree-adapter/unclosed-heredoc-sub.sh"
);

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
            vec!["X=1", "echo", "hi"],
            vec!["read", "-r", "line"],
            vec!["echo", "$line"],
        ]
    );
    assert!(parsed.commands[0].pipeline && parsed.commands[0].pipes_to_next);
    assert!(parsed.commands[1].pipeline && !parsed.commands[1].pipes_to_next);
    assert_eq!(parsed.heredoc_ranges.len(), 2);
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
        crate::mask::mask_github_expressions(WORD_FORMS_FIXTURE).expect("closed expressions");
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
    assert_eq!(forms.heredoc_ranges.len(), 2);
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
    assert_eq!(unread.heredoc_ranges.len(), 2);
    assert_eq!(unread.unread_heredoc_substitution, Some(2));

    let piped = super::parse_ordered("cat <<'EOF' | bash\ncargo insta accept\nEOF\n", true, false);
    assert_eq!(command_words(&piped), vec![vec!["cat"], vec!["bash"]]);
    assert!(piped.commands[0].pipeline && piped.commands[0].pipes_to_next);
    assert!(piped.commands[1].pipeline && !piped.commands[1].pipes_to_next);
}

#[test]
fn variadics_assignments_test_commands_skips_and_arithmetic_ranges() {
    let variadic = super::parse_variadics(r#"echo "$@" "${arr[@]}" "$HOME""#);
    assert!(variadic.commands[0].words[1].expansion_may_split);
    assert!(variadic.commands[0].words[2].expansion_may_split);
    assert!(!variadic.commands[0].words[3].expansion_may_split);

    let assigns = super::parse_ordered(
        "URL=\"https://downloads.example.test/a\"\nARR=(\"x\" \"$ITEM\")\nMAP[$KEY]=val\nMODE=ci echo \"$LABEL\"\n",
        true,
        false,
    );
    assert_eq!(
        command_words(&assigns),
        vec![
            vec!["URL=https://downloads.example.test/a"],
            vec!["ARR=(x $ITEM)"],
            vec!["MAP[$KEY]=val"],
            vec!["MODE=ci", "echo", "$LABEL"],
        ]
    );
    assert_eq!(assigns.commands[1].words[0].parameter_expansions.len(), 1);
    assert_eq!(assigns.commands[2].words[0].parameter_expansions.len(), 1);
    assert_eq!(assigns.commands[3].words[2].parameter_expansions.len(), 1);

    let tests = super::parse_ordered("[ -v ACME_A ]\n[[ -v ACME_B ]]\n", true, false);
    assert_eq!(
        command_words(&tests),
        vec![
            vec!["[", "-v", "ACME_A", "]"],
            vec!["[[", "-v", "ACME_B", "]]"]
        ]
    );

    let case_pat = super::parse_ordered("case \"$K\" in \"$PAT\") echo ok ;; esac", true, false);
    let pat_cmd = case_pat
        .commands
        .iter()
        .find(|cmd| cmd.words.iter().any(|w| w.header))
        .expect("case pattern command");
    assert_eq!(pat_cmd.words[0].text, "$PAT");
    assert_eq!(pat_cmd.words[0].parameter_expansions, vec![(0, 4)]);

    let skips = super::parse_ordered(
        "# integrity-check: skip reason=fixture\ncurl https://downloads.example.test/a\ncurl https://downloads.example.test/b # integrity-check: skip reason=inline\n",
        true,
        true,
    );
    assert_eq!(skips.skip_lines, vec![2, 3]);

    let arith = super::parse_ordered(
        "(( count++ ))\nfor (( i=0; i<3; i++ )); do echo \"$i\"; done\n",
        true,
        false,
    );
    assert_eq!(arith.arithmetic_ranges.len(), 2);

    let multi = super::parse_variadics(r#"echo "$FIRST_VAR $SECOND_VAR""#);
    let word = &multi.commands[0].words[1];
    assert_eq!(word.text, "$FIRST_VAR $SECOND_VAR");
    assert_eq!(word.parameter_expansions, vec![(0, 10), (11, 11)]);

    let dollar_tail = super::parse_variadics("tool '$MODE'$\ntool $MODE$");
    assert_eq!(dollar_tail.commands[0].words[1].text, "$MODE$");
    assert_eq!(dollar_tail.commands[1].words[1].text, "$MODE$");
}

#[test]
fn echo_backtick_expands_only_on_bourne_step_path() {
    let script = "curl `echo https://downloads.example.test/a`";
    let plain = super::parse_ordered(script, true, false);
    assert_eq!(
        command_words(&plain),
        vec![vec!["curl", "`echo https://downloads.example.test/a`"]]
    );
    let step = super::parse_step_bourne(script, false, false);
    assert_eq!(
        command_words(&step),
        vec![vec!["curl", "echo", "https://downloads.example.test/a"]]
    );
    assert_eq!(
        substitution_bodies(&step),
        vec![(1, "echo https://downloads.example.test/a".to_owned())]
    );
}

#[test]
fn array_append_is_assignment_and_double_quoted_backticks_unescape() {
    let append = super::parse_variadics("acme_args+=(--item-number $ITEM_NUMBER)");
    assert_eq!(append.commands.len(), 1);
    assert!(crate::download_integrity::words::command_at(&append.commands[0].words).is_none());
    assert_eq!(append.commands[0].words[0].parameter_expansions.len(), 1);

    let nested_append = super::parse_variadics("acme_args+=(--item-number $(git commit -m hi))");
    assert!(
        crate::download_integrity::words::command_at(&nested_append.commands[0].words).is_none()
    );
    assert_eq!(
        substitution_bodies(&nested_append),
        vec![(1, "git commit -m hi".to_owned())]
    );

    let bt = super::parse_variadics(r#"echo "`echo \"first; tar -xf a.tar\"`""#);
    assert_eq!(
        substitution_bodies(&bt),
        vec![(1, r#"echo "first; tar -xf a.tar""#.to_owned())]
    );

    let expr = super::parse_variadics(r#"bash -c "tar -cf \"${{ matrix.name }}.tar\" dist""#);
    assert!(expr.commands[0].words[2].script_commands_are_written());
}

#[test]
fn mixed_quoted_script_single_quoted_regex_and_prefix_append() {
    for (script, expected) in [
        (
            r#"bash -c 'echo \$ACME_UNUSED; '"echo \\ok""#,
            r#"echo \$ACME_UNUSED; echo \ok"#,
        ),
        (
            r#"bash -c 'echo \`curl -fsSL https://downloads.example.test/x\`; '"echo \\ok""#,
            r#"echo \`curl -fsSL https://downloads.example.test/x\`; echo \ok"#,
        ),
        (
            r#"bash -c 'echo \$A; '"echo \"hi\"""#,
            r#"echo \$A; echo "hi""#,
        ),
        (
            r#"bash -c 'echo literal; '"echo \$ACME_USED""#,
            r#"echo literal; echo $ACME_USED"#,
        ),
    ] {
        let parsed = super::parse_step_bourne(script, false, false);
        assert_eq!(parsed.commands[0].words[2].script(), expected, "{script}");
    }

    fn reads(parsed: &Parse) -> Vec<&str> {
        parsed
            .commands
            .iter()
            .flat_map(|cmd| &cmd.words)
            .flat_map(|w| {
                w.parameter_expansions
                    .iter()
                    .map(|&(s, l)| &w.text[s..s + l])
            })
            .collect()
    }
    let quoted_regex = super::parse_variadics(r#"[[ "$REF" =~ '${ACME_UNUSED}' ]]"#);
    assert!(
        !reads(&quoted_regex).contains(&"${ACME_UNUSED}"),
        "{:?}",
        reads(&quoted_regex)
    );
    let dquoted_regex = super::parse_variadics(r#"[[ "$REF" =~ "${ACME_USED}" ]]"#);
    assert!(reads(&dquoted_regex).contains(&"${ACME_USED}"));

    for (script, cmd) in [
        ("A+=x cargo insta accept", "cargo"),
        ("A+=x git commit -m x", "git"),
    ] {
        let parsed = super::parse_variadics(script);
        let found = words::command_at(&parsed.commands[0].words).map(|(name, _)| name);
        assert_eq!(found.as_deref(), Some(cmd), "{script}");
    }
}
