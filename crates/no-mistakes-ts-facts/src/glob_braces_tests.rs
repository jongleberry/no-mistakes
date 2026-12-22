use super::*;

fn expand(pattern: &str) -> Vec<String> {
    expand_braces(pattern).unwrap()
}

#[test]
fn a_pattern_without_braces_is_returned_unchanged() {
    assert_eq!(expand("./routes/*.ts"), ["./routes/*.ts"]);
}

#[test]
fn each_alternative_keeps_its_own_dot_and_slash() {
    assert_eq!(
        expand("./routes/{.hidden,public}.ts"),
        ["./routes/.hidden.ts", "./routes/public.ts"]
    );
    assert_eq!(expand("./{a/b,c}.ts"), ["./a/b.ts", "./c.ts"]);
}

#[test]
fn nested_and_repeated_groups_expand_in_order() {
    assert_eq!(expand("{a,{b,c}}"), ["a", "b", "c"]);
    assert_eq!(expand("{a,b}{1,2}"), ["a1", "a2", "b1", "b2"]);
}

#[test]
fn escaped_classed_and_comma_less_braces_stay_literal() {
    assert_eq!(expand(r"x\{a,b\}"), [r"x\{a,b\}"]);
    assert_eq!(expand("[{]a}.ts"), [r"[{]a\}.ts"]);
    assert_eq!(expand("x{a}.ts"), [r"x\{a\}.ts"]);
}

#[test]
fn forms_that_cannot_be_expanded_exactly_are_errors() {
    assert_eq!(expand_braces("x{1..3}.ts"), Err(BraceError::Range));
    assert_eq!(expand_braces("x{a,b.ts"), Err(BraceError::Unbalanced));
    assert_eq!(expand_braces("x{a{b,c}}.ts"), Err(BraceError::Unbalanced));
}

#[test]
fn the_expansion_count_is_capped() {
    let limit = "{a,b}".repeat(8);
    assert_eq!(expand(&limit).len(), MAX_BRACE_EXPANSIONS);
    assert_eq!(expand_braces(&"{a,b}".repeat(9)), Err(BraceError::TooMany));
    assert_eq!(
        expand_braces(&format!("{{{}}}", "a,".repeat(300))),
        Err(BraceError::TooMany)
    );
}

#[test]
fn classes_and_escapes_inside_groups_hide_their_braces_and_commas() {
    assert_eq!(expand("{[!,],b}x"), ["[!,]x", "bx"]);
    assert_eq!(expand(r"{a\,b,c}"), [r"a\,b", "c"]);
    assert_eq!(expand("{[a\\]b],c}"), ["[a\\]b]", "c"]);
    assert_eq!(expand("[x{a,b}"), ["[xa", "[xb"]);
}

#[test]
fn extglob_groups_are_found_but_plain_parentheses_and_escapes_are_not() {
    for pattern in [
        "a/@(b|c).ts",
        "?(a).ts",
        "*(a).ts",
        "+(a).ts",
        "!(a).ts",
        "!(a)/b.ts",
    ] {
        assert!(has_extglob(pattern), "{pattern}");
    }
    for pattern in [
        "(marketing)/*.ts",
        "a/\\(b\\).ts",
        "[@](a).ts",
        "a/b.ts",
        "a(b).ts",
    ] {
        assert!(!has_extglob(pattern), "{pattern}");
    }
}
