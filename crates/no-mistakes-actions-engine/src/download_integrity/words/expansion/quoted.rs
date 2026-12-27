//! Characters that a quote or a backslash keeps literal inside an expansion.

use super::{push_expansion, Frame, ANSI_C};

pub(super) fn step_quoted(
    frames: &mut Vec<Frame>,
    quote: char,
    chars: &[char],
    index: &mut usize,
    word: &mut String,
    line: &mut usize,
) {
    let ch = chars[*index];
    if matches!(quote, '"' | ANSI_C) && ch == '\\' && *index + 1 < chars.len() {
        push_escaped(chars, index, word, line);
        return;
    }
    if quote == '"' && push_expansion(frames, chars, index, word) {
        return;
    }
    if (quote == ANSI_C && ch == '\'') || (quote != ANSI_C && ch == quote) {
        frames.last_mut().expect("active frame").quote = '\0';
    }
    word.push(ch);
    *index += 1;
}

pub(super) fn push_escaped(chars: &[char], index: &mut usize, word: &mut String, line: &mut usize) {
    word.push(chars[*index]);
    word.push(chars[*index + 1]);
    if chars[*index + 1] == '\n' {
        *line += 1;
    }
    *index += 2;
}
