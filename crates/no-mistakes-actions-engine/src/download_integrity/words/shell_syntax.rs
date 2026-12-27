use crate::command_lex::heredoc::char_delimiter_quoted;

/// Shell syntax inside `$(...)` where an apostrophe is literal text.
///
/// Comments, here-document bodies and `$'...'` strings never open a quote
/// frame.
pub(super) struct Heredoc {
    delimiter: String,
    strip_tabs: bool,
}

pub(super) fn is_escaped(chars: &[char], index: usize) -> bool {
    chars[..index]
        .iter()
        .rev()
        .take_while(|character| **character == '\\')
        .count()
        % 2
        != 0
}

/// Text written inside `"…"`, without the backslash Bash removes before `"`,
/// `\`, `$` or a backtick.
pub(super) fn unescape_quoted(chars: &[char]) -> String {
    let removed = |at: usize| {
        chars[at] == '\\'
            && matches!(chars.get(at + 1), Some('"' | '\\' | '$' | '`'))
            && !is_escaped(chars, at)
    };
    let kept = (0..chars.len()).filter(|&at| !removed(at));
    kept.map(|at| chars[at]).collect()
}

pub(super) fn is_special_parameter(next: Option<&char>) -> bool {
    matches!(next, Some(&('@' | '*' | '#' | '?' | '-' | '$' | '!')))
}

pub(super) fn quoted_special_len(
    quoting: Option<char>,
    ch: char,
    next: Option<&char>,
) -> Option<usize> {
    if quoting != Some('"') {
        return None;
    }
    if ch == '$' && is_special_parameter(next) {
        return Some(2);
    }
    (ch == '`').then_some(1)
}

pub(super) fn is_dollar_expansion_starter(next: Option<&char>) -> bool {
    next.is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '{' | '('))
        || is_special_parameter(next)
}

pub(super) fn quoted_reference_len(after_dollar: &[char]) -> Option<usize> {
    let braced = after_dollar.first() == Some(&'{');
    let name = &after_dollar[usize::from(braced)..];
    let len = name
        .iter()
        .take_while(|character| character.is_ascii_alphanumeric() || **character == '_')
        .count();
    if len == 0 || (braced && name.get(len) != Some(&'}')) {
        return None;
    }
    Some(len + if braced { 3 } else { 1 })
}

pub(super) fn is_ansi_c_start(chars: &[char], index: usize) -> bool {
    let mut run = 0;
    let mut at = index;
    while at > 0 && chars[at - 1] == '$' && !is_escaped(chars, at - 1) {
        run += 1;
        at -= 1;
    }
    run % 2 == 1
}

pub(super) fn is_comment_start(chars: &[char], index: usize) -> bool {
    chars[index] == '#'
        && index > 0
        && matches!(chars[index - 1], ' ' | '\t' | '\n' | '(' | ';' | '&' | '|')
}

pub(super) fn take_comment(chars: &[char], index: &mut usize, word: &mut String) {
    while *index < chars.len() && chars[*index] != '\n' {
        word.push(chars[*index]);
        *index += 1;
    }
}

pub(super) fn take_heredoc_start(
    chars: &[char],
    index: &mut usize,
    word: &mut String,
) -> Option<Heredoc> {
    if chars[*index] != '<'
        || chars.get(*index + 1) != Some(&'<')
        || chars.get(*index + 2) == Some(&'<')
        || (*index > 0 && chars[*index - 1] == '<')
    {
        return None;
    }
    let mut at = *index + 2;
    let strip_tabs = chars.get(at) == Some(&'-');
    if strip_tabs {
        at += 1;
    }
    let (delimiter, width, quoted) = char_delimiter_quoted(&chars[at..]);
    if delimiter.is_empty() && !quoted {
        return None;
    }
    let stop = at + width;
    word.extend(&chars[*index..stop]);
    *index = stop;
    Some(Heredoc {
        delimiter,
        strip_tabs,
    })
}

/// Called at the newline ending the line that holds the here-document
/// operators. The caller already counted that newline, so it is uncounted here
/// and every newline pushed below is counted once.
pub(super) fn take_heredoc_bodies(
    chars: &[char],
    index: &mut usize,
    word: &mut String,
    line: &mut usize,
    pending: &mut Vec<Heredoc>,
) {
    *line -= 1;
    for doc in pending.drain(..) {
        while *index < chars.len() {
            word.push('\n');
            *line += 1;
            *index += 1;
            let start = *index;
            while *index < chars.len() && chars[*index] != '\n' {
                *index += 1;
            }
            let text: String = chars[start..*index].iter().collect();
            word.push_str(&text);
            let body = if doc.strip_tabs {
                text.trim_start_matches('\t')
            } else {
                text.as_str()
            };
            if body == doc.delimiter {
                break;
            }
        }
    }
}
