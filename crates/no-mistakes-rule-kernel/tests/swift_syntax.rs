use no_mistakes_rule_kernel::syntax::{
    has_syntax_error, unparsed_file_message, SWIFT_PARSE_FAILURE,
};

fn is_rejected(source: &str) -> bool {
    is_rejected_in(tree_sitter_swift::LANGUAGE.into(), source)
}

fn is_rejected_in(language: tree_sitter::Language, source: &str) -> bool {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language).expect("compatible grammar");
    let tree = parser.parse(source, None).expect("parsed");
    has_syntax_error(tree.root_node())
}

#[test]
fn the_unit_value_is_not_a_syntax_error() {
    for source in [
        "completion(.success(()))",
        "next.resume(returning: ())",
        "func wait() -> Void { return () }",
        "let done: Void = ()",
        "func reset(to value: Void = ()) {}",
        "let pair = (1, ())",
        "let next = ready ? () : ()",
        "let next = cached ?? ()",
        "let done = items.map { _ in () }",
        "let same = () == value",
        "send(( ))",
        "send((\n    // nothing\n))",
        "switch result {\ncase .success(()): stop()\ndefault: ()\n}",
    ] {
        assert!(!is_rejected(source), "{source}");
    }
}

#[test]
fn other_errors_are_still_errors() {
    for source in [
        "send((,))",
        "switch result {\ncase .success((,)): stop()\ndefault: break\n}",
        "send(()",
        "let next = (",
        "let done: Void = ()\nfunc broken( {",
        // The parser adds the missing name as a token that the tree does not show.
        "let = 3",
        "import ",
        "func f(item: ) {}",
        "let = 3\nlet done: Void = ()",
        "let = ()",
        "func f(item: = ()) {}",
        // Valid Swift that the grammar does not recover from.
        "let all = [()]",
        "let run = { () }",
        "let same = () == ()",
        "switch result { case (): stop() }",
        "if ready { () } else { stop() }",
    ] {
        assert!(is_rejected(source), "{source}");
    }
}

#[test]
fn a_missing_name_is_an_error_in_other_languages() {
    let is_rejected = |source| is_rejected_in(tree_sitter_c_sharp::LANGUAGE.into(), source);
    assert!(is_rejected("class A { int = 3; }"));
    assert!(!is_rejected("class A { int size = 3; }"));
}

#[test]
fn only_the_swift_message_allows_for_a_valid_file() {
    assert_eq!(
        unparsed_file_message("failed to parse Go source", "a rule can check it"),
        "failed to parse Go source. Repair this file so a rule can check it."
    );
    assert_eq!(
        unparsed_file_message(SWIFT_PARSE_FAILURE, "a rule can check it"),
        "no-mistakes could not parse this Swift file. If it does not compile, repair it so a rule can check it. If it compiles, its syntax is not supported yet."
    );
}
