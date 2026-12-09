use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

pub(super) fn normalize(sql: &str, ignore_qualifiers: bool) -> Option<String> {
    if !sql.contains('$') {
        return None;
    }
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .with_unescape(false)
        .tokenize()
    else {
        return Some(sql.to_owned());
    };
    if !tokens
        .iter()
        .any(|token| matches!(token, Token::DollarQuotedString(_)))
    {
        return None;
    }

    let tokens: Vec<_> = tokens
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let qualification_at = |start| {
        matches!(
            tokens.get(start..start + 3),
            Some([Token::Word(_), Token::Period, Token::Word(_)])
        )
    };
    let mut output = String::with_capacity(sql.len());
    let mut after_period = false;
    for (index, token) in tokens.iter().enumerate() {
        let period = matches!(token, Token::Period);
        // Work on identifier tokens so a dot inside a literal never strips its contents.
        if ignore_qualifiers
            && (qualification_at(index)
                || (period && index.checked_sub(1).is_some_and(qualification_at)))
        {
            continue;
        }
        if !output.is_empty() && !after_period && !period {
            output.push(' ');
        }
        match token {
            Token::Word(word) if word.quote_style.is_none() => {
                output.extend(word.value.chars().flat_map(char::to_lowercase));
            }
            other => output.push_str(&other.to_string()),
        }
        after_period = period;
    }
    Some(output)
}
