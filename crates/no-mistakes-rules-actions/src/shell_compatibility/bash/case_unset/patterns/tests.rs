use super::subject_vars_from_header;
use crate::shell_compatibility::bash::state::State;
use crate::shell_compatibility::lex::{Lexer, Shell};

#[test]
fn case_subject_derivation_stops_at_a_repeated_variable() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/case-scoped-unset/unresolved.sh"
    ));
    let mut state = State::default();
    state.record_derivation("derived", "original", false);
    state.record_derivation("original", "derived", true);

    let mut matched = false;
    Lexer::new(source, Shell::Bash).commands(|words, _, _| {
        if words.first().is_some_and(|word| word.raw == "case")
            && words.get(1).is_some_and(|word| word.raw == "\"$derived\"")
        {
            let header: Vec<_> = words[1..].iter().collect();
            assert_eq!(
                subject_vars_from_header(&header, &state.derived_from),
                vec![("derived".to_owned(), true), ("original".to_owned(), false)]
            );
            matched = true;
        }
    });
    assert!(matched);
}
