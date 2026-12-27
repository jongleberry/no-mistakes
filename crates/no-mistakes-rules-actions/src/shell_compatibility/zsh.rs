use super::lex::{assignment, command_words, Lexer, Shell};

pub use no_mistakes_actions_engine::ids::ZSH_READONLY_PARAMETER as RULE_ID;

#[must_use]
pub fn has_shebang(source: &str) -> bool {
    crate::shebang::interpreter(source).as_deref() == Some("zsh")
}

#[must_use]
pub fn scan(source: &str) -> Vec<(&str, usize)> {
    let mut hits = Vec::new();
    let mut hidden_scope = None;
    Lexer::new(source, Shell::Zsh).commands(|words, scope, _| {
        if hidden_scope.is_some_and(|hidden| hidden > scope) {
            hidden_scope = None;
        }
        let mut command = command_words(&words).peekable();
        while let Some(word) = command.next_if(|word| assignment(word.raw).is_some()) {
            if hidden_scope.is_none() && uses_status(word.raw) {
                hits.push(("status", word.line));
            }
        }
        if !command
            .next()
            .is_some_and(|word| matches!(word.raw, "local" | "typeset" | "declare"))
        {
            return;
        }
        let mut hide = false;
        let mut global = false;
        while let Some(word) = command.next_if(|word| word.raw.starts_with('-') && word.raw != "--")
        {
            let flags = &word.raw[1..];
            if flags.contains(['f', 'm', 'p']) {
                return;
            }
            hide |= flags.contains('h');
            global |= flags.contains('g');
        }
        command.next_if(|word| word.raw == "--");
        for word in command.filter(|word| uses_status(word.raw)) {
            if hide && !global && scope > 0 {
                hidden_scope.get_or_insert(scope);
            } else if hidden_scope.is_none() && (!hide || assignment(word.raw).is_some()) {
                hits.push(("status", word.line));
            }
        }
    });
    hits
}

fn uses_status(word: &str) -> bool {
    word == "status" || assignment(word).is_some_and(|(name, _)| name == "status")
}

#[cfg(test)]
mod tests;
