use super::commands;

fn words(script: &str) -> Vec<Vec<String>> {
    commands(script)
        .commands
        .into_iter()
        .map(|command| command.into_iter().map(|word| word.text).collect())
        .collect()
}

#[test]
fn redirects_and_their_operands_are_not_arguments() {
    for script in [
        "cmd >out a b",
        "cmd > out a b",
        "cmd >>out a b",
        "cmd >|out a b",
        "cmd <in a b",
        "cmd <>in a b",
        "cmd <<<text a b",
        "cmd <<< 'two words' a b",
        "cmd 2>/dev/null a b",
        "cmd >&2 a b",
        "cmd 2>&1 a b",
        "cmd 2>&- a b",
        "cmd <&0 a b",
        "cmd &>out a b",
        "cmd &>>out a b",
        "cmd >\\\n out a b",
        "cmd >\"$GITHUB_OUTPUT\" a b",
        "cmd >${{ runner.temp }}/log a b",
        "cmd >${DIR:-my logs}/log a b",
        "cmd >$((n)).log a b",
        ">out cmd a b",
        "cmd a b >",
    ] {
        assert_eq!(words(script), [["cmd", "a", "b"]], "{script:?}");
    }
}

#[test]
fn an_operator_takes_no_word_from_the_next_command() {
    for script in ["a >\nb c", "a >; b c", "a > && b c", "a >| | b c"] {
        assert_eq!(words(script), [vec!["a"], vec!["b", "c"]], "{script:?}");
    }
}

#[test]
fn quoted_digits_and_operators_stay_arguments() {
    assert_eq!(
        words("a \">\" '2>&1' \\> b"),
        [["a", ">", "2>&1", ">", "b"]]
    );
    assert_eq!(words("a \"2\">x 3\\4>y b2>z"), [["a", "2", "34", "b2"]]);
    assert_eq!(words("a 2&>x"), [["a", "2"]]);
}

#[test]
fn comparisons_and_expansions_are_not_redirects() {
    for (script, expected) in [
        ("(( a>b )) x", vec!["((", "a>b", "))", "x"]),
        ("x=$((1>(2))) >o y", vec!["x=$((1>(2)))", "y"]),
        ("[[ $a > b ]] >o", vec!["[[", "$a", ">", "b", "]]"]),
        ("[[ a ]]>o y", vec!["[[", "a", "]]", "y"]),
        (
            "echo ${{ a > b }} >o",
            vec!["echo", "${{", "a", ">", "b", "}}"],
        ),
        ("echo ${x//>/_} >o", vec!["echo", "${x//>/_}"]),
        (
            "echo $(( 1 << 2 )) >o",
            vec!["echo", "$((", "1", "<<", "2", "))"],
        ),
    ] {
        assert_eq!(words(script), [expected], "{script:?}");
    }
}

#[test]
fn process_and_command_substitutions_stay_as_written() {
    for (script, expected) in [
        (
            "diff <(git log a) b",
            vec!["diff", "<(git", "log", "a)", "b"],
        ),
        ("a > >(tee log)", vec!["a", ">(tee", "log)"]),
        ("a < <(b c)", vec!["a", "<(b", "c)"]),
        ("a >$(date +%s).log", vec!["a", "$(date", "+%s).log"]),
        ("a >`date +%s`.log", vec!["a", "`date", "+%s`.log"]),
        ("x=$(a b >o)", vec!["x=$(a", "b"]),
        ("a <<<\"$(b c)\"", vec!["a", "$(b c)"]),
        ("a >>\"log-$(date)\"", vec!["a", "log-$(date)"]),
    ] {
        assert_eq!(words(script), [expected], "{script:?}");
    }
}

#[test]
fn collapse_substitutions_borrows_single_quoted_command_substitutions() {
    let quoted = "pnpm --filter 'foo $(a b)'";
    assert!(matches!(
        super::bash_bounds::collapse_substitutions(quoted).text,
        std::borrow::Cow::Borrowed(s) if s == quoted
    ));
}
