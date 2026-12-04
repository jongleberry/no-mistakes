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

    let newline_concat = from_source("SELECT 'a'\n'b', 'unterminated", true);
    let multi_newline_concat = from_source("SELECT 'a'\n\n'b', 'unterminated", true);
    let space_adjacent = from_source("SELECT 'a' 'b', 'unterminated", true);
    let comment_newline = from_source("SELECT 'a' /* c */\n'b', 'unterminated", true);
    let comment_space = from_source("SELECT 'a' /* c */ 'b', 'unterminated", true);
    assert_eq!(newline_concat, multi_newline_concat);
    assert_ne!(newline_concat, space_adjacent);
    assert_eq!(comment_newline, comment_space);
    assert_ne!(
        from_source("SELECT E'a'\n'b', 'unterminated", true),
        from_source("SELECT E'a' 'b', 'unterminated", true)
    );
}

#[test]
fn prefixed_literals_do_not_continue_a_previous_string() {
    assert_eq!(
        from_source("SELECT 'a'\n E'b', 'unterminated", true),
        from_source("SELECT 'a' E'b', 'unterminated", true)
    );
}

#[test]
fn hexadecimal_literal_backslashes_are_preserved() {
    assert_ne!(
        from_source(r"SELECT X'\1', 'unterminated", true),
        from_source("SELECT X'1', 'unterminated", true)
    );
}

#[test]
fn unicode_path_preserves_ordinary_string_spelling() {
    assert_eq!(
        from_source("SELECT /* U & 'x' */ 'it''s' FROM ;", true),
        from_source("SELECT /* U&'x' */ 'it''s' FROM ;", true)
    );
}

#[test]
fn lexer_failure_at_the_first_unicode_literal_retains_the_unlexed_source() {
    assert_eq!(
        from_source("U&'unterminated", true),
        vec!["U&'unterminated"]
    );
}
