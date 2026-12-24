pub(super) struct Argument<'a> {
    pub(super) text: &'a str,
    /// Single quotes keep `$` as text.
    pub(super) literal: bool,
    pub(super) rest: &'a str,
}

/// Splits the first shell argument from the rest of a command.
pub(super) fn split_arg(input: &str) -> Argument<'_> {
    let input = input.trim_start();
    let (body, end, literal) = if let Some(body) = input.strip_prefix('\'') {
        (body, body.find('\'').unwrap_or(body.len()), true)
    } else if let Some(body) = input.strip_prefix('"') {
        (body, quoted_end(body), false)
    } else {
        let end = word_end(input);
        return Argument {
            text: &input[..end],
            literal: false,
            rest: &input[end..],
        };
    };
    Argument {
        text: &body[..end],
        literal,
        rest: body.get(end + 1..).unwrap_or(""),
    }
}

/// The end of an unquoted word: a space or `>>` outside quotes and
/// substitutions.
fn word_end(input: &str) -> usize {
    let mut at = 0;
    while let Some(ch) = input[at..].chars().next() {
        let rest = &input[at..];
        if ch.is_whitespace() || rest.starts_with(">>") {
            return at;
        }
        at += token_len(rest, ch);
    }
    at
}

/// The closing `"` of a double-quoted word. A quote inside `$(...)` or
/// backticks belongs to the inner command.
fn quoted_end(body: &str) -> usize {
    let mut at = 0;
    while let Some(ch) = body[at..].chars().next() {
        if ch == '"' {
            return at;
        }
        // A single quote is an ordinary character between double quotes.
        at += if ch == '\'' {
            1
        } else {
            token_len(&body[at..], ch)
        };
    }
    at
}

/// The length of the token at the start of `rest`: a quoted part, a
/// substitution, an escaped character, or one character.
fn token_len(rest: &str, ch: char) -> usize {
    let len = match ch {
        '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
        '\'' | '`' => rest[1..].find(ch).map_or(rest.len(), |end| end + 2),
        '"' => 1 + quoted_end(&rest[1..]) + 1,
        '$' if rest.starts_with("$(") => 2 + substitution_end(&rest[2..]) + 1,
        _ => ch.len_utf8(),
    };
    len.min(rest.len())
}

/// The `)` that closes a `$(` command.
fn substitution_end(body: &str) -> usize {
    let mut at = 0;
    let mut depth = 0usize;
    while let Some(ch) = body[at..].chars().next() {
        match ch {
            ')' if depth == 0 => return at,
            ')' => depth -= 1,
            '(' => depth += 1,
            _ => {}
        }
        at += token_len(&body[at..], ch);
    }
    at
}

#[cfg(test)]
mod tests;
