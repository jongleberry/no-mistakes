use super::super::bindings::transcripts;
use super::*;

fn tokens(text: &str) -> Vec<TokenTree> {
    text.parse::<TokenStream>().unwrap().into_iter().collect()
}

/// The body after a call: one text for each round, or why there is none.
fn expand(matcher: &str, call: &str, body: &str) -> Result<Option<Vec<String>>, Miss> {
    let found = fit(&tokens(matcher), &tokens(call))?;
    let texts = transcripts(&tokens(body), &found);
    Ok(texts.map(|rounds| {
        let texts = rounds.into_iter().map(TokenStream::from_iter);
        texts.map(|round| same(&round.to_string())).collect()
    }))
}

fn same(text: &str) -> String {
    // The space between two tokens can differ.
    let tokens = text.parse::<TokenStream>().unwrap().to_string();
    tokens.split_whitespace().collect()
}

#[test]
fn each_parameter_gets_its_own_argument() {
    let cases: [(&str, &str, &str, &[&str]); 14] = [
        ("$a:ident, $b:ident", "x, y", "$b", &["y"]),
        ("$a:literal", "-1", "$a", &["-1"]),
        ("$a:literal", "true", "$a", &["true"]),
        (
            "$a:expr, $b:tt",
            "f(1) + 2, [z]",
            "$a $b",
            &["f(1) + 2 [z]"],
        ),
        (
            "$a:ty = $b:path",
            "Vec<u8> = a::b",
            "$b $a",
            &["a::b Vec<u8>"],
        ),
        (
            "$v:vis $n:ident",
            "pub(crate) x",
            "$v $n",
            &["pub(crate) x"],
        ),
        ("$v:vis", "", "$v x", &["x"]),
        (
            "#[$m:meta] $b:block",
            "#[path = \"a\"] { x }",
            "$m $b",
            &["path = \"a\" { x }"],
        ),
        // Repeated around the code, and inside it.
        ("$($a:ident),* $(,)?", "x, y,", "$a", &["x", "y"]),
        (
            "$($a:ident),*",
            "x, y",
            "$crate::m!($($a);*)",
            &["crate::m!(x; y)"],
        ),
        ("$($a:ident)?", "x", "$a", &["x"]),
        (
            "($a:ident) $($b:ident)*",
            "(x) y z",
            "$a $b",
            &["x y", "x z"],
        ),
        (
            "$($a:ident: $($b:ident)*);*",
            "x: p q; y: r",
            "$a $b",
            &["x p", "x q", "y r"],
        ),
        (
            "$($a:ident: $($b:ident)*);*",
            "x: p q; y: r",
            "$($a($($b),*))*",
            &["x(p, q) y(r)"],
        ),
    ];
    for (matcher, call, body, expected) in cases {
        let expected = expected.iter().map(|text| same(text)).collect();
        assert_eq!(expand(matcher, call, body), Ok(Some(expected)), "{matcher}");
    }
}

#[test]
fn a_rule_that_does_not_fit_is_told_from_one_that_cannot_be_judged() {
    let not = [
        ("", "x"),
        ("$a:ident", ""),
        ("$a:ident", "\"x\""),
        ("$a:ident", "_"),
        ("$a:literal", "x"),
        ("$a:literal", "+ 1"),
        ("$a:block", "(x)"),
        ("@one $a:ident", "@two x"),
        ("($a:ident)", "[x]"),
        ("$($a:ident),+", ""),
    ];
    for (matcher, call) in not {
        assert_eq!(
            expand(matcher, call, ""),
            Err(Miss::No),
            "{matcher} | {call}"
        );
    }
    let unsure = [
        ("$a:ident", "$x"),
        ("x", "$x"),
        ("", "$x"),
        ("$a:pat", "x"),
        ("$a:expr", "="),
        ("$($a:expr),*", "="),
        ("$($a:ident) , , , *", "x"),
    ];
    for (matcher, call) in unsure {
        assert_eq!(
            expand(matcher, call, ""),
            Err(Miss::Unsure),
            "{matcher} | {call}"
        );
    }
}

#[test]
fn a_body_that_does_not_match_its_parameters_has_no_rounds() {
    let bodies = [
        // Not bound, not repeated together, and repeated without a parameter.
        ("$a:ident", "x", "$b"),
        ("$($a:ident)* , $($b:ident)*", "x y, z", "$a $b"),
        ("$a:ident", "x", "$(y)*"),
        ("$a:ident", "x", "$($b)*"),
        ("$($a:ident)*", "x", "$($a) , , , *"),
    ];
    for (matcher, call, body) in bodies {
        assert_eq!(expand(matcher, call, body), Ok(None), "{body}");
    }
}

#[test]
fn only_macro_rules_have_rules() {
    let count = |text: &str| rules(text.parse().unwrap()).map(|rules| rules.len());
    assert_eq!(count("() => {}; ($a:ident) => { x }"), Some(2));
    assert_eq!(count("() => {};"), Some(1));
    for other in ["", "($a:ident) { x }", "() -> {}", "() => {} x"] {
        assert_eq!(count(other), None, "{other}");
    }
}
