use crate::download_integrity::words::{self, Dialect, Parse};

fn substitution_bodies(parsed: &Parse) -> Vec<(usize, String)> {
    parsed
        .substitutions
        .iter()
        .map(|(line, _, body)| (*line, body.clone()))
        .collect()
}

fn command_words(parsed: &Parse) -> Vec<Vec<&str>> {
    parsed
        .commands
        .iter()
        .map(|cmd| cmd.words.iter().map(|w| w.text.as_str()).collect())
        .collect()
}

fn variable_reads(parsed: &Parse) -> Vec<Vec<&str>> {
    parsed
        .commands
        .iter()
        .map(|cmd| {
            cmd.words
                .iter()
                .flat_map(|word| {
                    word.parameter_expansions
                        .iter()
                        .map(|&(start, len)| &word.text[start..start + len])
                })
                .collect()
        })
        .collect()
}

#[test]
fn tree_and_scanner_agree_on_commands_dynamic_substitutions_and_reads() {
    let cases = [
        "echo $VAR",
        r#"echo "$VAR""#,
        "echo ${VAR}",
        r#"echo "${VAR}""#,
        "echo ${VAR:-x}",
        r#"echo "${VAR:-x}""#,
        r#"echo "${#VAR}""#,
        r#"echo "${arr[@]}""#,
        "LC_ALL=$LOCALE sha256sum -c sums.txt",
        r#"bash -c 'echo "$1"' _ $ARG"#,
        "echo $(cmd)",
        r#"echo "$(cmd)""#,
        r#"echo "$A $(cmd)""#,
        r#"echo "$(a) $(b)""#,
        r#"echo "$A `cmd`""#,
        "echo `cmd`",
        "echo $((1 + 2))",
        r#"[[ "$REF" =~ ^v$ACME_VERSION ]]"#,
        r#"[[ "$REF" =~ ^v${ACME_VERSION} ]]"#,
        r#"[[ "$REF" == @($ACME_GLOB|other) ]]"#,
        r#"[[ "$REF" == *$ACME_GLOB* ]]"#,
    ];
    for script in cases {
        let tree_ord = super::parse_ordered(script, true, false);
        let scan_ord = words::parse_ordered(script, true, false);
        assert_parity(script, "ordered", &tree_ord, &scan_ord);

        let tree_var = super::parse_variadics(script);
        let scan_var = words::parse_variadics_step(script, false);
        assert_parity(script, "variadics", &tree_var, &scan_var);

        let tree_step = super::parse_step_bourne(script, false, false);
        let scan_step = words::scan::run(script, false, false, false, Dialect::Bourne);
        assert_eq!(
            substitution_bodies(&tree_step),
            substitution_bodies(&scan_step),
            "step substitutions: {script}"
        );
    }
}

fn flat_reads(p: &Parse) -> Vec<&str> {
    variable_reads(p).into_iter().flatten().collect()
}

fn assert_parity(script: &str, mode: &str, tree: &Parse, scan: &Parse) {
    assert_eq!(
        flat_reads(tree),
        flat_reads(scan),
        "{mode} variable reads: {script}"
    );
    // The hand scanner splits extglob `@(a|b)` on `|`; tree-sitter keeps one token.
    if script.contains("@(") {
        return;
    }
    assert_eq!(
        command_words(tree),
        command_words(scan),
        "{mode} commands: {script}"
    );
    let is_test = script.starts_with("[[");
    for (t_cmd, s_cmd) in tree.commands.iter().zip(&scan.commands) {
        assert_eq!(t_cmd.dynamic, s_cmd.dynamic, "{mode} dynamic: {script}");
        if is_test {
            continue;
        }
        for (tw, sw) in t_cmd.words.iter().zip(&s_cmd.words) {
            assert_eq!(
                (
                    tw.expansion_may_split,
                    tw.bare_expansion,
                    tw.quoted_expansion,
                    &tw.parameter_expansions
                ),
                (
                    sw.expansion_may_split,
                    sw.bare_expansion,
                    sw.quoted_expansion,
                    &sw.parameter_expansions
                ),
                "{mode} word `{}` in: {script}",
                tw.text
            );
        }
    }
}

#[test]
fn script_unescape_matches_bourne_scanner_and_preserves_single_quotes() {
    let cases = [
        r#"bash -c "echo \"hi\"""#,
        r#"bash -c "echo \\path""#,
        r#"bash -c "echo \\\\path""#,
        r#"bash -c "echo \$HOME""#,
        r#"bash -c "echo \`curl -fsSL https://downloads.example.test/a\`""#,
        r#"bash -c "echo \$(curl -fsSL https://downloads.example.test/a)""#,
        r#"bash -c "echo \"x\" && echo \$Y && echo \\z""#,
    ];
    for script in cases {
        let tree = super::parse_step_bourne(script, false, false);
        let scan = words::scan::run(script, false, false, false, Dialect::Bourne);
        let tree_word = &tree.commands[0].words[2];
        let scan_word = &scan.commands[0].words[2];
        assert_eq!(tree_word.script(), scan_word.script(), "{script}");
    }

    let single = super::parse_step_bourne(r#"bash -c 'echo \$HOME'"#, false, false);
    assert_eq!(single.commands[0].words[2].script(), r#"echo \$HOME"#);
}

#[test]
fn quoted_substitutions_with_leading_whitespace_keep_bodies() {
    for (script, expected) in [
        (r#"echo "$A $(cmd)""#, vec![(1, "cmd".to_owned())]),
        (
            r#"echo "$(a) $(b)""#,
            vec![(1, "a".to_owned()), (1, "b".to_owned())],
        ),
        (r#"echo "$A `cmd`""#, vec![(1, "cmd".to_owned())]),
        (r#"cat > "$A $(cmd)""#, vec![(1, "cmd".to_owned())]),
    ] {
        let parsed = super::parse_variadics(script);
        assert_eq!(substitution_bodies(&parsed), expected, "{script}");
    }
}

#[test]
fn conditional_and_c_for_parse_directly_without_errors() {
    let cases = [
        r#"if [[ -n "$CI" ]]; then echo ok & git commit -m x; fi"#,
        r#"[[ -f x ]] && echo ok & git commit -m x"#,
        r#"if (( 1 )); then echo ok & git commit -m x; fi"#,
        r#"for (( i=0; i<1; i++ )); do echo ok & git commit -m x; done"#,
    ];
    for script in cases {
        assert!(super::try_parse_variadics(script).is_some(), "{script}");
    }
}

#[test]
fn opaque_regex_and_extglob_tokens_record_parameter_expansions() {
    let cases = [
        (r#"[[ "$REF" =~ ^v$ACME_VERSION ]]"#, "$ACME_VERSION"),
        (r#"[[ "$REF" =~ ^v${ACME_VERSION} ]]"#, "${ACME_VERSION}"),
        (r#"[[ "$REF" == @($ACME_GLOB|other) ]]"#, "$ACME_GLOB"),
        (
            r#"case "$REF" in @($ACME_CASE|other)) echo ok ;; esac"#,
            "$ACME_CASE",
        ),
        (
            r#"case "$REF" in *$ACME_CASE*) echo ok ;; esac"#,
            "$ACME_CASE",
        ),
    ];
    for (script, expected) in cases {
        let parsed = super::parse_variadics(script);
        let refs: Vec<&str> = variable_reads(&parsed).into_iter().flatten().collect();
        assert!(refs.contains(&expected), "{script}: {refs:?}");
    }

    let escaped = super::parse_variadics(r#"[[ "$REF" =~ \$LITERAL ]]"#);
    let escaped_refs: Vec<&str> = variable_reads(&escaped).into_iter().flatten().collect();
    assert!(
        !escaped_refs.contains(&"$LITERAL"),
        "escaped dollar recorded: {escaped_refs:?}"
    );
}

#[test]
fn exec_redirects_agree_for_special_parameters_and_backticks() {
    use words::Redirect::{None, Possible};
    let fixture = include_str!("../../../../fixtures/bash-tree-adapter/empty-exec.sh");
    for parsed in [
        super::parse_step_bourne(fixture, false, false),
        words::scan::run(fixture, false, false, false, Dialect::Bourne),
    ] {
        let expected = [
            Possible, Possible, Possible, Possible, None, None, None, None,
        ];
        assert_eq!(parsed.commands.len(), expected.len());
        for (command, redirect) in parsed.commands.iter().zip(expected) {
            assert!(
                command.redirects_shell == redirect,
                "{}",
                command.words[1].text
            );
        }
    }
}
