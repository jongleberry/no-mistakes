use super::{direct_module_load, matching_parens};

#[test]
fn direct_module_load_skips_regex_literals_with_quotes_and_parens() {
    assert!(direct_module_load(
        "require('./columns', /['\")]+/g)",
        false
    ));
    assert!(!direct_module_load(
        "require('./columns', /['\")]+/g",
        false
    ));
    assert!(!direct_module_load(
        "require('./columns' + 'unterminated)",
        false
    ));
}

#[test]
fn matching_parens_ignores_parens_inside_strings_comments_and_regexes() {
    let source = "f(/'\\)'/g, ')', /* ) */ g(x))";
    let pairs = matching_parens(source);
    let outer = source.find('(').unwrap();
    let inner = source.rfind('(').unwrap();
    assert_eq!(pairs.get(&outer), Some(&(source.len() - 1)));
    assert_eq!(pairs.get(&inner), Some(&(source.len() - 2)));

    assert!(matching_parens("f(/* unterminated").is_empty());
    assert!(matching_parens("x = /unclosed\n(a)").contains_key(&14));
    assert!(matching_parens("x = /trailing\\").is_empty());
    assert!(matching_parens("x = /esc\\\n(a)").contains_key(&10));
}

#[test]
fn saved_slash_forms_pin_visible_call_parens() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-sql-fragment-escape/fixtures/slash-lexing/slash-forms.js"
    ));
    let pairs = matching_parens(source.trim_end());
    let regex_call = source.find("record(/").expect("regex argument") + "record".len();
    let regex_call_end = source.find("/g);").expect("regex closing slash") + "/g".len();
    assert_eq!(pairs.get(&regex_call), Some(&regex_call_end));
    for (marker, relative_close) in [
        ("require(", None),
        ("afterParen(", Some(1)),
        ("afterBracket(", Some(1)),
        ("afterBrace(", None),
        ("afterIncrement(", None),
        ("singleDivisor(", Some(1)),
    ] {
        let open = source.find(marker).expect(marker) + marker.len() - 1;
        assert_eq!(
            pairs.get(&open).copied(),
            relative_close.map(|relative| open + relative),
            "{marker}"
        );
    }
}
