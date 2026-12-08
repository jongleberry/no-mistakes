use sqlparser::tokenizer::Token;

pub(super) enum NewUse {
    /// Proven assignment to the column.
    Write,
    /// A write-like use of `NEW` this scanner cannot judge.
    Unknown,
    /// Not a write to the column.
    Read,
}

fn word_is(token: Option<&Token>, kw: &str) -> bool {
    matches!(
        token,
        Some(Token::Word(word)) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(kw)
    )
}

fn assigns(token: Option<&Token>) -> bool {
    matches!(token, Some(Token::Assignment | Token::Eq))
}

/// `INTO` directly before `index` that is not the `INSERT INTO` table clause.
fn is_into_target(tokens: &[Token], index: usize) -> bool {
    let at = |back: usize| index.checked_sub(back).and_then(|i| tokens.get(i));
    word_is(at(1), "STRICT") || (word_is(at(1), "INTO") && !word_is(at(2), "INSERT"))
}

/// True when a statement-level `INTO` target list precedes `index`.
fn in_into_list(tokens: &[Token], index: usize) -> bool {
    tokens[..index]
        .iter()
        .rev()
        .take_while(|token| **token != Token::SemiColon)
        .enumerate()
        .any(|(back, token)| {
            let into = word_is(Some(token), "INTO");
            let insert = index
                .checked_sub(back + 2)
                .is_some_and(|i| word_is(tokens.get(i), "INSERT"));
            into && !insert
        })
}

/// Classifies the `NEW` word at `index` with respect to `column`.
pub(super) fn classify_new_use(
    tokens: &[Token],
    index: usize,
    column: &str,
    at_stmt_start: bool,
) -> NewUse {
    if index > 0 && tokens[index - 1] == Token::Period {
        return NewUse::Read;
    }
    let prev = index.checked_sub(1).and_then(|prev| tokens.get(prev));
    let into_target = is_into_target(tokens, index);
    if tokens.get(index + 1) != Some(&Token::Period) {
        let whole_row_write = (at_stmt_start && assigns(tokens.get(index + 1))) || into_target;
        return if whole_row_write {
            NewUse::Unknown
        } else {
            NewUse::Read
        };
    }
    let Some(Token::Word(col_word)) = tokens.get(index + 2) else {
        return NewUse::Read;
    };
    let matches = if col_word.quote_style.is_some() {
        col_word.value == column
    } else {
        col_word.value.to_ascii_lowercase() == column
    };
    if !matches {
        return NewUse::Read;
    }
    let after = tokens.get(index + 3);
    if at_stmt_start && assigns(after) || into_target {
        NewUse::Write
    } else if at_stmt_start && matches!(after, Some(Token::LBracket | Token::Period))
        || matches!(prev, Some(Token::Comma)) && in_into_list(tokens, index)
    {
        NewUse::Unknown
    } else {
        NewUse::Read
    }
}
