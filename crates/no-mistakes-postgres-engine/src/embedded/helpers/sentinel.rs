use std::ops::Range;

mod value_context;

/// A Unicode noncharacter: it never appears in real SQL and differs from the
/// internal placeholder's `U+10FFFF`, so placeholder counting and renumbering
/// ignore it.
pub const MARK: char = '\u{10FFFE}';

pub fn encode(site: usize) -> String {
    format!("{MARK}{site}{MARK}")
}

/// Byte range and site index of every well-formed marker, in text order.
pub fn find_all(text: &str) -> Vec<(Range<usize>, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(relative) = text[at..].find(MARK) {
        let start = at + relative;
        let digits_start = start + MARK.len_utf8();
        let digits = text[digits_start..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let end = digits_start + digits;
        let well_formed = digits > 0 && text[end..].starts_with(MARK);
        if !well_formed {
            at = digits_start;
            continue;
        }
        let close = end + MARK.len_utf8();
        if let Ok(site) = text[digits_start..end].parse() {
            found.push((start..close, site));
        }
        at = close;
    }
    found
}

pub fn contains(text: &str) -> bool {
    !find_all(text).is_empty()
}

/// Standalone fragment text cannot keep an import-projection marker: nothing
/// later fills that copy. Give each marker a fresh ordinary placeholder number,
/// leaving the call template's own markers untouched for projection.
pub fn replace_with_placeholders(text: &str) -> String {
    let next = crate::embedded::placeholders::markers(text)
        .filter(|(_, internal, _)| *internal == crate::embedded::placeholders::INTERNAL_PLACEHOLDER)
        .filter_map(|(at, internal, _)| {
            let after = &text[at + internal.len()..];
            let digits = after.bytes().take_while(u8::is_ascii_digit).count();
            after[..digits].parse::<usize>().ok()
        })
        .max()
        .unwrap_or(0)
        + 1;
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for (offset, (range, _)) in find_all(text).into_iter().enumerate() {
        out.push_str(&text[cursor..range.start]);
        out.push_str(&crate::embedded::placeholders::internal_placeholder(
            next + offset,
        ));
        cursor = range.end;
    }
    out.push_str(&text[cursor..]);
    out
}

pub fn is_bare(text: &str) -> bool {
    let holes = find_all(text);
    let hole_bytes: usize = holes.iter().map(|(range, _)| range.len()).sum();
    !holes.is_empty() && hole_bytes == text.len()
}

/// Text before the first marker.
pub fn prefix(text: &str) -> &str {
    find_all(text)
        .first()
        .map_or(text, |(range, _)| &text[..range.start])
}

pub fn in_identifier_slot(text: &str, hole_start: usize) -> bool {
    identifier_slot(text, hole_start, true)
}

pub fn in_relation_slot(text: &str, hole_start: usize) -> bool {
    identifier_slot(text, hole_start, false)
}

pub fn value_position(text: &str) -> bool {
    let trimmed = text.trim_end();
    let Some(tail) = trimmed.chars().next_back() else {
        return false;
    };
    if matches!(tail, '=' | '<' | '>' | '+' | '-' | '*' | '/') {
        return true;
    }
    let word = last_ident(trimmed);
    if word.eq_ignore_ascii_case("limit") || word.eq_ignore_ascii_case("offset") {
        return true;
    }
    group_value(trimmed) || value_context::recognizes(trimmed, tail, word)
}

fn group_value(trimmed: &str) -> bool {
    let Some(open) = trimmed.rfind('(') else {
        return false;
    };
    if trimmed[open + 1..].contains(')') {
        return false;
    }
    let inside = trimmed[open + 1..].trim_end();
    if !(inside.is_empty() || inside.ends_with(',')) {
        return false;
    }
    let before = trimmed[..open].trim_end();
    if identifier_list(before) {
        return false;
    }
    let word = last_ident(before);
    if word.eq_ignore_ascii_case("values") {
        return true;
    }
    !word.is_empty()
        && ![
            "and", "or", "not", "where", "having", "on", "when", "then", "else", "select",
        ]
        .iter()
        .any(|keyword| word.eq_ignore_ascii_case(keyword))
}

/// Whether the word tokens before an open parenthesis name an identifier
/// list — an INSERT column list after INTO (a plain, `ONLY` or
/// schema-qualified table), an ON CONFLICT target or a join USING list —
/// where a bound value cannot stand.
fn identifier_list(before: &str) -> bool {
    let tokens: Vec<&str> = before
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .filter(|piece| !piece.is_empty() && piece.bytes().any(|byte| byte != b'.'))
        .collect();
    let len = tokens.len();
    if len >= 2
        && tokens[len - 1].eq_ignore_ascii_case("conflict")
        && tokens[len - 2].eq_ignore_ascii_case("on")
    {
        return true;
    }
    if len >= 1 && tokens[len - 1].eq_ignore_ascii_case("using") {
        return true;
    }
    if len >= 2
        && ["into", "update", "table"]
            .iter()
            .any(|keyword| tokens[len - 2].eq_ignore_ascii_case(keyword))
    {
        return true;
    }
    len >= 3
        && tokens[len - 2].eq_ignore_ascii_case("only")
        && tokens[len - 3].eq_ignore_ascii_case("into")
}

fn last_ident(text: &str) -> &str {
    let end = text.trim_end();
    let start = end
        .rfind(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .map(|at| at + end[at..].chars().next().map(char::len_utf8).unwrap_or(0))
        .unwrap_or(0);
    &end[start..]
}

fn identifier_slot(text: &str, hole_start: usize, columns: bool) -> bool {
    let before = &text[..hole_start];
    let Some(ch) = before.chars().next_back() else {
        return false;
    };
    let head = if ch.is_ascii_alphanumeric() || ch == '_' {
        before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_')
    } else if ch.is_whitespace() {
        before
    } else {
        return false;
    };
    let word = head
        .trim_end()
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .find(|word| !word.is_empty())
        .unwrap_or("");
    (columns && word.eq_ignore_ascii_case("select"))
        || ["from", "join", "update", "into", "table"]
            .iter()
            .any(|keyword| word.eq_ignore_ascii_case(keyword))
}
