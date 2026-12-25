use no_mistakes_rules_actions::download_integrity::words;
use std::borrow::Cow;

#[derive(Clone, Copy)]
enum Open {
    Single(usize),
    Double(usize),
    Paren,
    Backtick,
}

/// The command text from `pnpm_start` up to the delimiter closing the
/// surrounding subshell, substitution, backtick, or quoted `-c` script.
pub(super) fn command_slice(source: &str, pnpm_start: usize) -> Cow<'_, str> {
    slice_at(source, pnpm_start, 0)
}

fn slice_at(source: &str, pnpm_start: usize, depth: usize) -> Cow<'_, str> {
    if depth >= 8 {
        return Cow::Borrowed(&source[pnpm_start..]);
    }
    let masked = mask_heredocs(source, pnpm_start);
    let (stack, _) = scan_stack(&masked[..pnpm_start], false, false);
    match stack.last().copied() {
        Some(Open::Single(open)) => {
            let start = open + 1;
            let close = source[start..]
                .find('\'')
                .map_or(source.len(), |rel| start + rel);
            slice_at(&source[start..close], pnpm_start - start, depth + 1)
        }
        Some(Open::Double(open)) => {
            let (inner, mapped) = unescape_double(source, open + 1, pnpm_start);
            Cow::Owned(slice_at(&inner, mapped, depth + 1).into_owned())
        }
        Some(Open::Backtick) => {
            let end = scan_stack(&source[pnpm_start..], true, true)
                .1
                .map_or(source.len(), |rel| pnpm_start + rel);
            Cow::Borrowed(&source[pnpm_start..end])
        }
        None | Some(Open::Paren) => {
            let end = scan_stack(&source[pnpm_start..], true, false)
                .1
                .map_or(source.len(), |rel| pnpm_start + rel);
            Cow::Borrowed(&source[pnpm_start..end])
        }
    }
}

fn mask_heredocs(source: &str, upto: usize) -> Cow<'_, str> {
    if !source[..upto].contains("<<") {
        return Cow::Borrowed(source);
    }
    let ranges = words::parse(source).heredoc_ranges;
    if ranges.is_empty() {
        return Cow::Borrowed(source);
    }
    let offsets: Vec<_> = source.char_indices().map(|(offset, _)| offset).collect();
    let byte_at = |char_index| offsets.get(char_index).copied().unwrap_or(source.len());
    let mut bytes = source.as_bytes().to_vec();
    for range in ranges {
        for byte in &mut bytes[byte_at(range.start)..byte_at(range.end)] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
    Cow::Owned(String::from_utf8(bytes).unwrap_or_else(|_| source.to_owned()))
}

fn scan_stack(text: &str, stop_at_end: bool, stop_on_backtick: bool) -> (Vec<Open>, Option<usize>) {
    let mut stack = Vec::new();
    let mut at_word_start = true;
    let mut chars = text.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        match stack.last().copied() {
            Some(Open::Single(_)) => {
                if ch == '\'' {
                    stack.pop();
                    at_word_start = false;
                }
            }
            Some(Open::Double(_)) => match ch {
                '\\' => {
                    chars.next();
                }
                '"' => {
                    stack.pop();
                    at_word_start = false;
                }
                '$' if chars.peek().is_some_and(|(_, next)| *next == '(') => {
                    chars.next();
                    stack.push(Open::Paren);
                    at_word_start = true;
                }
                '`' => {
                    stack.push(Open::Backtick);
                    at_word_start = true;
                }
                _ => {}
            },
            None | Some(Open::Paren) | Some(Open::Backtick) => match ch {
                '\\' => {
                    chars.next();
                    at_word_start = false;
                }
                '#' if at_word_start => {
                    if stop_at_end && stack.is_empty() {
                        return (stack, Some(i));
                    }
                    while chars.peek().is_some_and(|(_, next)| *next != '\n') {
                        chars.next();
                    }
                }
                '\'' => {
                    stack.push(Open::Single(i));
                    at_word_start = false;
                }
                '"' => {
                    stack.push(Open::Double(i));
                    at_word_start = false;
                }
                '(' => {
                    stack.push(Open::Paren);
                    at_word_start = true;
                }
                ')' => {
                    if matches!(stack.last(), Some(Open::Paren)) {
                        stack.pop();
                        at_word_start = false;
                    } else if stop_at_end && stack.is_empty() {
                        return (stack, Some(i));
                    }
                }
                '`' => {
                    if matches!(stack.last(), Some(Open::Backtick)) {
                        stack.pop();
                        at_word_start = false;
                    } else if stop_at_end && stack.is_empty() && stop_on_backtick {
                        return (stack, Some(i));
                    } else {
                        stack.push(Open::Backtick);
                        at_word_start = true;
                    }
                }
                ';' | '|' | '&' | '\n' if stop_at_end && stack.is_empty() => {
                    return (stack, Some(i));
                }
                c if c.is_whitespace() || matches!(c, ';' | '|' | '&') => {
                    at_word_start = true;
                }
                _ => at_word_start = false,
            },
        }
    }
    (stack, None)
}

fn unescape_double(source: &str, start: usize, pnpm_start: usize) -> (String, usize) {
    let mut out = String::new();
    let mut mapped = None;
    let mut paren_depth = 0usize;
    let mut chars = source[start..].char_indices().peekable();
    while let Some((rel, ch)) = chars.next() {
        let abs = start + rel;
        if mapped.is_none() && abs >= pnpm_start {
            mapped = Some(out.len());
        }
        if ch == '\\' {
            if let Some((_, next)) = chars.next() {
                if next == '\n' {
                    continue;
                }
                if !matches!(next, '"' | '\\' | '$' | '`') {
                    out.push('\\');
                }
                out.push(next);
                continue;
            }
        }
        if ch == '$' && chars.peek().is_some_and(|(_, next)| *next == '(') {
            paren_depth += 1;
            out.push(ch);
            if let Some((_, next)) = chars.next() {
                out.push(next);
            }
            continue;
        }
        if ch == ')' && paren_depth > 0 {
            paren_depth -= 1;
        } else if ch == '"' && paren_depth == 0 {
            break;
        }
        out.push(ch);
    }
    let mapped = mapped.unwrap_or(out.len());
    (out, mapped)
}
