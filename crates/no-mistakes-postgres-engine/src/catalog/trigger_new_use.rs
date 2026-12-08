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
    let into_target = word_is(prev, "INTO") || word_is(prev, "STRICT");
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
        || matches!(prev, Some(Token::Comma))
            && !matches!(after, Some(Token::Comma | Token::RParen))
    {
        NewUse::Unknown
    } else {
        NewUse::Read
    }
}
