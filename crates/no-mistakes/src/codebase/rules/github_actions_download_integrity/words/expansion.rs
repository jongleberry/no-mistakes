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
            step_quoted(&mut frames, quote, chars, &mut index, word, line);
            continue;
        }
        if ch == '\\' && index + 1 < chars.len() {
            push_escaped(chars, &mut index, word, line);
            continue;
        }
        if matches!(frame_kind, FrameKind::CommandSub | FrameKind::Subshell)
            && step_command_sub_syntax(&mut frames, chars, &mut index, word, line)
        {
            continue;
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
        if ch == if frame_close == ')' { '(' } else { '{' } {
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

fn step_quoted(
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

fn step_command_sub_syntax(
    frames: &mut [Frame],
    chars: &[char],
    index: &mut usize,
    word: &mut String,
    line: &mut usize,
) -> bool {
    if is_comment_start(chars, *index) {
        take_comment(chars, index, word);
        return true;
    }
    if let Some(doc) = take_heredoc_start(chars, index, word) {
        if let Some(heredocs) = active_heredocs(frames) {
            heredocs.push(doc);
        }
        return true;
    }
    if chars[*index] == '\n' {
        if let Some(heredocs) = active_heredocs(frames).filter(|docs| !docs.is_empty()) {
            take_heredoc_bodies(chars, index, word, line, heredocs);
            return true;
        }
    }
    false
}

fn active_heredocs(frames: &mut [Frame]) -> Option<&mut Vec<Heredoc>> {
    frames
        .iter_mut()
        .rev()
        .find(|f| f.kind == FrameKind::CommandSub)
        .map(|f| &mut f.heredocs)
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
        }
        Some('(') => {
            frames.push(Frame::new(')', FrameKind::CommandSub));
            word.push_str("$(");
            *index += 2;
        }
        Some('{') => {
            frames.push(Frame::new('}', FrameKind::Param));
            word.push_str("${");
            *index += 2;
        }
        _ => return false,
    }
    true
}

fn push_escaped(chars: &[char], index: &mut usize, word: &mut String, line: &mut usize) {
    word.push(chars[*index]);
    word.push(chars[*index + 1]);
    if chars[*index + 1] == '\n' {
        *line += 1;
    }
    *index += 2;
}
