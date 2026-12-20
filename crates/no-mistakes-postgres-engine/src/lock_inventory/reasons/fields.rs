pub const PREVENTS: &str = "prevents:";
pub const CATEGORY: &str = "category:";
pub const WRITER: &str = "writer:";

pub const OTHER: &str = "other:";
pub fn category<'a>(text: &'a str, lower: &str) -> Option<&'a str> {
    field(text, lower, CATEGORY)
        .map(trim_category)
        .filter(|value| !value.is_empty())
}
fn trim_category(value: &str) -> &str {
    value.trim_matches(|ch: char| {
        ch.is_whitespace()
            || matches!(
                ch,
                '.' | '!'
                    | '?'
                    | ':'
                    | ';'
                    | ','
                    | '|'
                    | '-'
                    | '"'
                    | '\''
                    | '`'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
            )
    })
}
pub fn other<'a>(text: &'a str, lower: &str) -> Option<&'a str> {
    field(text, lower, OTHER).filter(|value| has_content(value))
}
fn field<'a>(text: &'a str, lower: &str, label: &str) -> Option<&'a str> {
    let start = find_label(lower, label)? + label.len();
    text[start..next_label_boundary(lower, start)]
        .split([';', ',', '\n'])
        .next()
        .map(str::trim)
}
pub fn next_label_boundary(lower: &str, after: usize) -> usize {
    [PREVENTS, WRITER, CATEGORY, OTHER]
        .into_iter()
        .filter_map(|label| find_label(&lower[after..], label))
        .min()
        .map_or(lower.len(), |offset| after + offset)
}

pub fn has_content(slice: &str) -> bool {
    let trimmed = slice
        .trim_matches(|ch: char| ch.is_whitespace() || matches!(ch, ';' | ',' | '-' | ':' | '|'));
    trimmed.chars().any(char::is_alphanumeric)
}

pub fn find_label(lower: &str, label: &str) -> Option<usize> {
    let bytes = lower.as_bytes();
    let first_char_bytes = label.chars().next()?.len_utf8();
    let mut start = 0;
    while let Some(relative) = lower[start..].find(label) {
        let pos = start + relative;
        let boundary =
            pos == 0 || !matches!(bytes[pos - 1], b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-');
        if boundary {
            return Some(pos);
        }
        start = pos + first_char_bytes;
    }
    None
}
