use super::*;

#[test]
fn unicode_quoted_identifiers_stay_distinct_from_bitwise_expressions() {
    let ident_upper = from_source(r#"SELECT U&"id" FROM ;"#, true);
    let ident_lower = from_source(r#"SELECT u&"id" FROM ;"#, true);
    let bitwise = from_source(r#"SELECT U & "id" FROM ;"#, true);
    let space_after = from_source(r#"SELECT U& "id" FROM ;"#, true);
    assert_eq!(ident_upper, ident_lower);
    assert_ne!(ident_upper, bitwise);
    assert_ne!(ident_upper, space_after);
    assert_eq!(ident_upper, vec!["select", r#"u&"id""#, "from"]);
    assert_eq!(bitwise, vec!["select", "u", "&", r#""id""#, "from"]);

    let unicode_str = from_source("SELECT U&'a\\0062' FROM users;", true);
    assert!(!unicode_str.is_empty());
    let truncated_unicode = from_source("SELECT U&'unterminated\n", true);
    assert!(!truncated_unicode.is_empty());
    let native = lex_native_with_prefix("SELECT 1; SELECT 2;");
    assert_eq!(statements(&native).count(), 2);

    let attached = from_source("SELECT 123abc FROM ;", true);
    let spaced = from_source("SELECT 123 abc FROM ;", true);
    let multi_spaced = from_source("SELECT 123   abc FROM ;", true);
    assert_eq!(spaced, multi_spaced);
    assert_ne!(attached, spaced);
    assert_eq!(attached, vec!["select", "123abc", "from"]);
}
