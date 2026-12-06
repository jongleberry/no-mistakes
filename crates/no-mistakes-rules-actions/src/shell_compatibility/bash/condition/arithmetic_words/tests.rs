use super::collect_arithmetic_writes;
use crate::shell_compatibility::lex::{Lexer, Shell};

#[test]
fn nested_arithmetic_subscripts_keep_outer_and_inner_writes() {
    let script = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/shell-compatibility/bash-arithmetic/nested-subscripts.sh"
    ));
    let mut writes = Vec::new();
    Lexer::new(script, Shell::Bash).commands(|words, _, _| {
        collect_arithmetic_writes(&words, |name| {
            writes.push(name.map(str::to_owned));
        });
    });
    assert_eq!(
        writes,
        ["a", "idx", "outer"].map(|name| Some(name.to_owned()))
    );
}
