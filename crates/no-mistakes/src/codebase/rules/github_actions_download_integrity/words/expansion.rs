use super::shell_syntax::{
    is_ansi_c_start, is_comment_start, take_comment, take_heredoc_bodies, take_heredoc_start,
    Heredoc,
};

pub(super) const ANSI_C: char = '\u{1}';

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameKind {
    CommandSub,
    Subshell,
    Arithmetic,
    Param,
}

struct Frame {
    close: char,
    kind: FrameKind,
    quote: char,
    heredocs: Vec<Heredoc>,
}

impl Frame {
    fn new(close: char, kind: FrameKind) -> Self {
        Self {
            close,
            kind,
            quote: '\0',
            heredocs: Vec::new(),
        }
    }
}

/// Walk one `$(...)`, `$((...))`, or `${...}` span.
///
/// Nested command substitutions start a fresh quote and here-document context.
/// Parameter expansions do not: bash still treats `'` as syntax inside
/// `"${name:-O'Reilly}"`.
pub(super) fn take_expansion(
    chars: &[char],
    mut index: usize,
    word: &mut String,
    line: &mut usize,
) -> (usize, bool) {
    let mut frames = Vec::new();
    push_expansion(&mut frames, chars, &mut index, word);
    while index < chars.len() && !frames.is_empty() {
        let ch = chars[index];
        if ch == '\n' {
            *line += 1;
        }
        let (frame_close, frame_kind, quote) = {
            let top = &frames[frames.len() - 1];
            (top.close, top.kind, top.quote)
        };
        if quote != '\0' {
            if matches!(quote, '"' | ANSI_C) && ch == '\\' && index + 1 < chars.len() {
                push_escaped(chars, &mut index, word, line);
                continue;
            }
            if quote == '"' && push_expansion(&mut frames, chars, &mut index, word) {
                continue;
            }
            if (quote == ANSI_C && ch == '\'') || (quote != ANSI_C && ch == quote) {
                let last = frames.len() - 1;
                frames[last].quote = '\0';
            }
            word.push(ch);
            index += 1;
            continue;
        }
        if ch == '\\' && index + 1 < chars.len() {
            push_escaped(chars, &mut index, word, line);
            continue;
        }
        if matches!(frame_kind, FrameKind::CommandSub | FrameKind::Subshell) {
            if is_comment_start(chars, index) {
                take_comment(chars, &mut index, word);
                continue;
            }
            if let Some(doc) = take_heredoc_start(chars, &mut index, word) {
                if let Some(heredocs) = active_heredocs(&mut frames) {
                    heredocs.push(doc);
                }
                continue;
            }
            if ch == '\n' {
                if let Some(heredocs) = active_heredocs(&mut frames).filter(|docs| !docs.is_empty())
                {
                    take_heredoc_bodies(chars, &mut index, word, line, heredocs);
                    continue;
                }
            }
        }
        if ch == '\'' || ch == '"' {
            let last = frames.len() - 1;
            frames[last].quote = if ch == '\'' && is_ansi_c_start(chars, index) {
                ANSI_C
            } else {
                ch
            };
            word.push(ch);
            index += 1;
            continue;
        }
        if push_expansion(&mut frames, chars, &mut index, word) {
            continue;
        }
        if ch == frame_close {
            frames.pop();
            word.push(ch);
            index += 1;
            continue;
        }
        if ch == opener_for(frame_close) {
            let kind = match frame_kind {
                FrameKind::CommandSub => FrameKind::Subshell,
                other => other,
            };
            frames.push(Frame::new(frame_close, kind));
            word.push(ch);
            index += 1;
            continue;
        }
        word.push(ch);
        index += 1;
    }
    (index, frames.is_empty())
}

fn active_heredocs(frames: &mut [Frame]) -> Option<&mut Vec<Heredoc>> {
    frames
        .iter_mut()
        .rev()
        .find(|frame| frame.kind == FrameKind::CommandSub)
        .map(|frame| &mut frame.heredocs)
}

fn push_expansion(
    frames: &mut Vec<Frame>,
    chars: &[char],
    index: &mut usize,
    word: &mut String,
) -> bool {
    if chars.get(*index) != Some(&'$') {
        return false;
    }
    match chars.get(*index + 1) {
        Some('(') if chars.get(*index + 2) == Some(&'(') => {
            frames.push(Frame::new(')', FrameKind::Arithmetic));
            frames.push(Frame::new(')', FrameKind::Arithmetic));
            word.push_str("$((");
            *index += 3;
            true
        }
        Some('(') => {
            frames.push(Frame::new(')', FrameKind::CommandSub));
            word.push_str("$(");
            *index += 2;
            true
        }
        Some('{') => {
            frames.push(Frame::new('}', FrameKind::Param));
            word.push_str("${");
            *index += 2;
            true
        }
        _ => false,
    }
}

fn push_escaped(chars: &[char], index: &mut usize, word: &mut String, line: &mut usize) {
    word.push(chars[*index]);
    word.push(chars[*index + 1]);
    if chars[*index + 1] == '\n' {
        *line += 1;
    }
    *index += 2;
}

fn opener_for(close: char) -> char {
    if close == ')' { '(' } else { '{' }
}
