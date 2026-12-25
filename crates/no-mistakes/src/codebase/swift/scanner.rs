pub(crate) fn string_arg(source: &str, label: &str) -> Option<String> {
    let colon = find_label_colon(source, label)?;
    let quote = source[colon + 1..]
        .char_indices()
        .find_map(|(offset, ch)| (!ch.is_whitespace()).then_some((colon + 1 + offset, ch)))?;
    if quote.1 != '"' {
        return None;
    }
    read_static_string(source, quote.0).map(|(value, _)| value)
}

/// A one-line string literal without interpolation, and the index after it.
pub(crate) fn read_static_string(source: &str, quote_index: usize) -> Option<(String, usize)> {
    if source[quote_index..].starts_with("\"\"\"") {
        return None;
    }
    read_quoted_string(source, quote_index)
        .filter(|(value, _)| !value.contains("\\(") && !value.contains('\n'))
}

/// The value of a labeled argument when the whole argument is one static string
/// expression: string literals joined by `+`, nothing else. Unlike `string_arg`,
/// which stops at the first literal, this rejects a literal that is only a part
/// of the expression (`"Core" + edition` in either order). An identifier is
/// rejected even when it names a top-level `let` constant, because the argument
/// text alone cannot prove what the constant holds.
pub(crate) fn static_string_arg(source: &str, label: &str) -> Option<String> {
    let colon = find_label_colon(source, label)?;
    let mut scanner = Scanner::new(source);
    scanner.skip_to(colon + 1);
    let mut value = String::new();
    let mut literals = 0usize;
    let mut expect_literal = true;
    while let Some(index) = scanner.next_code_index() {
        let ch = source[index..].chars().next()?;
        if ch.is_whitespace() {
            continue;
        }
        if ch == '"' && expect_literal {
            let (text, _) = read_static_string(source, index)?;
            value.push_str(&text);
            literals += 1;
            expect_literal = false;
            continue;
        }
        if ch == '+' && !expect_literal {
            expect_literal = true;
            continue;
        }
        if (ch == ',' || ch == ')') && !expect_literal {
            break;
        }
        return None;
    }
    (literals > 0 && !expect_literal).then_some(value)
}

pub(crate) fn find_label_colon(source: &str, label: &str) -> Option<usize> {
    let mut scanner = Scanner::new(source);
    while let Some(index) = scanner.next_code_index() {
        let rest = &source[index..];
        if !rest.starts_with(label) {
            continue;
        }
        let before_ok = index == 0
            || !source[..index]
                .chars()
                .next_back()
                .is_some_and(is_identifier_char);
        let after = index + label.len();
        let after_ok = source[after..]
            .chars()
            .next()
            .is_some_and(|ch| !is_identifier_char(ch));
        if !before_ok || !after_ok {
            continue;
        }
        let Some((offset, ch)) = source[after..]
            .char_indices()
            .find(|(_, ch)| !ch.is_whitespace())
        else {
            continue;
        };
        if ch == ':' {
            return Some(after + offset);
        }
    }
    None
}

pub(crate) fn find_matching_delimiter(
    source: &str,
    open_index: usize,
    open_char: char,
    close_char: char,
) -> Option<usize> {
    let mut scanner = Scanner::new(source);
    scanner.skip_to(open_index);
    let mut depth = 0usize;
    while let Some(index) = scanner.next_code_index() {
        let ch = source[index..].chars().next()?;
        if ch == open_char {
            depth += 1;
        } else if ch == close_char {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

pub(crate) fn read_quoted_string(source: &str, quote_index: usize) -> Option<(String, usize)> {
    let mut value = String::new();
    let mut escaped = false;
    for (offset, ch) in source[quote_index + 1..].char_indices() {
        if escaped {
            value.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
            value.push(ch);
        } else if ch == '"' {
            return Some((value, quote_index + 1 + offset + ch.len_utf8()));
        } else {
            value.push(ch);
        }
    }
    None
}

pub(crate) struct Scanner<'a> {
    source: &'a str,
    index: usize,
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self { source, index: 0 }
    }

    pub(crate) fn skip_to(&mut self, index: usize) {
        self.index = index;
    }

    pub(crate) fn next_code_index(&mut self) -> Option<usize> {
        while self.index < self.source.len() {
            let index = self.index;
            let ch = self.source[index..].chars().next()?;
            if self.source[index..].starts_with("//") {
                self.index = self.source[index..]
                    .find('\n')
                    .map_or(self.source.len(), |offset| index + offset + 1);
                continue;
            }
            if self.source[index..].starts_with("/*") {
                self.index = block_comment_end(self.source, index);
                continue;
            }
            if ch == '"' {
                self.index = read_quoted_string(self.source, index)
                    .map_or(self.source.len(), |(_, next)| next);
                return Some(index);
            }
            self.index += ch.len_utf8();
            return Some(index);
        }
        None
    }
}

fn block_comment_end(source: &str, start: usize) -> usize {
    let mut depth = 0usize;
    let mut index = start;
    while index < source.len() {
        if source[index..].starts_with("/*") {
            depth += 1;
            index += 2;
        } else if source[index..].starts_with("*/") {
            depth -= 1;
            index += 2;
            if depth == 0 {
                return index;
            }
        } else {
            index += source[index..].chars().next().map_or(1, char::len_utf8);
        }
    }
    source.len()
}

pub(crate) fn is_identifier_char(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
