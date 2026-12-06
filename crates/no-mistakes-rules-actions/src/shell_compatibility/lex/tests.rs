use super::{Lexer, Shell};

#[test]
fn named_fd_prefixes_are_redirections_on_commands_and_groups() {
    let script = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/shell-compatibility/bash-arithmetic/named-redirection.sh"
    ));
    let mut redirects = Vec::new();
    Lexer::new(script, Shell::Bash).commands(|words, _, _| {
        redirects.extend(
            words
                .into_iter()
                .filter(|word| word.redirect)
                .map(|word| word.raw),
        );
    });
    assert_eq!(redirects, ["{fd}", "/dev/null", "{out}", "/dev/null"]);
}
