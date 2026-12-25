use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};

/// True when executed SQL is missing a leading `/* name */` annotation.
///
/// A batch of nothing but `BEGIN` / `COMMIT` / `ROLLBACK` statements is exempt,
/// including when it carries leading block comments.
pub fn sql_requires_query_annotation(sql: &str) -> bool {
    transaction_command_prefix(sql).is_none() && !has_leading_query_annotation(sql)
}

#[doc(hidden)]
pub fn has_leading_query_annotation(sql: &str) -> bool {
    leading_query_annotation(sql).is_some()
}

/// Name from the same leading comment recognized by the annotation rule.
pub fn leading_query_annotation(sql: &str) -> Option<&str> {
    let tokens = tokens(sql);
    let first = tokens.iter().find(|token| !is_space(token))?;
    let Token::Whitespace(Whitespace::MultiLineComment(body)) = first else {
        return None;
    };
    // The body is the source text after the opening `/*`.
    let body = sql.trim_start().get(2..2 + body.len())?;
    Some(body.trim()).filter(|name| !name.is_empty())
}

/// Whether the visible text of a batch of transaction commands bounds its first
/// keyword, for a prefix proof of SQL whose end is unknown.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionPrefix {
    /// The text ends with the keyword, so an unknown suffix may extend the word.
    OpenWord,
    /// The keyword is followed by something, so the command is proven.
    Bounded,
}

/// `None` unless every statement in `sql` starts with `BEGIN`, `COMMIT` or
/// `ROLLBACK`.
#[doc(hidden)]
pub fn transaction_command_prefix(sql: &str) -> Option<TransactionPrefix> {
    let tokens = tokens(sql);
    let mut statement_start = true;
    let mut commands = 0;
    for token in &tokens {
        match token {
            Token::Whitespace(Whitespace::SingleLineComment { .. }) if commands == 0 => {
                return None;
            }
            Token::Whitespace(_) => {}
            Token::SemiColon => {
                statement_start = true;
            }
            Token::Word(word) if statement_start => {
                // Trailing Unicode punctuation, which the lexer keeps in the
                // word, still ends the keyword.
                let keyword = word
                    .value
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .next()
                    .unwrap_or_default();
                let command = word.quote_style.is_none()
                    && ["BEGIN", "COMMIT", "ROLLBACK"]
                        .iter()
                        .any(|command| keyword.eq_ignore_ascii_case(command));
                if !command {
                    return None;
                }
                statement_start = false;
                commands += 1;
            }
            _ if statement_start => return None,
            _ => {}
        }
    }
    if commands == 0 {
        return None;
    }
    let open_word = matches!(tokens.last(), Some(Token::Word(_)))
        && tokens
            .iter()
            .filter(|token| !matches!(token, Token::Whitespace(_)))
            .count()
            == 1;
    Some(if open_word {
        TransactionPrefix::OpenWord
    } else {
        TransactionPrefix::Bounded
    })
}

// An error later in the text keeps the tokens read before it.
fn tokens(sql: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let _ = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location_into_buf(&mut tokens);
    tokens.into_iter().map(|token| token.token).collect()
}

fn is_space(token: &Token) -> bool {
    matches!(
        token,
        Token::Whitespace(Whitespace::Space | Whitespace::Newline | Whitespace::Tab)
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
