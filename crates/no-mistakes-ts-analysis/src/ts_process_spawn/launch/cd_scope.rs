//! Tracks `cd` and `pushd` across shell commands, scoped to the `(...)` group
//! that contains them.

use super::super::resolve::{has_script_extension, looks_like_file_path};
use super::super::runtime::Runtime;
use super::folder::Folder;
use super::{Element, Launch};

pub(super) struct CdScope {
    enabled: bool,
    active: bool,
    pending: bool,
    command_start: bool,
    skip_args: bool,
    quote: Option<char>,
    stack: Vec<bool>,
    closed: usize,
}

impl CdScope {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            active: false,
            pending: false,
            command_start: true,
            skip_args: false,
            quote: None,
            stack: Vec::new(),
            closed: 0,
        }
    }

    pub(super) fn active(&self) -> bool {
        self.active
    }

    /// Counts group parentheses in words consumed outside the main loop
    /// (by `runner_prefix`, `mid_command_runner`, or flag-value skips).
    pub(super) fn advance(&mut self, elements: &[Element], from: usize, to: usize) {
        if !self.enabled {
            return;
        }
        for element in elements.get(from..to).into_iter().flatten() {
            if let Element::Word(word) = element {
                let continued = self.quote.is_some();
                self.count_word(word);
                if !continued && !word.contains('=') {
                    self.command_start = false;
                }
            }
        }
    }

    /// Observes one word and returns `true` when it belongs to a `cd`/`pushd`
    /// command whose arguments should be skipped.
    pub(super) fn observe(&mut self, word: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let continued = self.quote.is_some();
        self.count_word(word);
        if self.command_start && !continued {
            let trimmed = word.trim_start_matches(['(', '{']);
            if !trimmed.is_empty()
                && !word.contains('=')
                && !matches!(
                    trimmed,
                    "then" | "do" | "else" | "elif" | "if" | "while" | "until"
                )
            {
                self.command_start = false;
                if matches!(trimmed, "cd" | "pushd") {
                    self.pending = true;
                    self.skip_args = true;
                }
            }
        }
        self.skip_args
    }

    /// Advances across a shell operator, committing any `cd`/`pushd` from the
    /// command that just ended and restoring any groups that closed in it.
    pub(super) fn end_command(&mut self) {
        self.active |= self.pending;
        for _ in 0..self.closed {
            if let Some(prev) = self.stack.pop() {
                self.active = prev;
            }
        }
        self.pending = false;
        self.closed = 0;
        self.quote = None;
        self.command_start = true;
        self.skip_args = false;
    }

    fn count_word(&mut self, word: &str) {
        let (opens, closes) = count_parens(word, &mut self.quote);
        for _ in 0..opens {
            self.stack.push(self.active);
        }
        self.closed += closes;
    }
}

/// Counts unmatched `(` and `)` outside quotes in `word`, so balanced `$(...)`
/// inside a word such as `V=$(date)` contributes `(0, 0)`.
fn count_parens(word: &str, quote: &mut Option<char>) -> (usize, usize) {
    let (mut opens, mut closes, mut escaped) = (0usize, 0usize, false);
    for ch in word.chars() {
        let was_escaped = std::mem::take(&mut escaped);
        if let Some(open) = *quote {
            if ch == open && !was_escaped {
                *quote = None;
            }
            escaped = ch == '\\' && open == '"' && !was_escaped;
            continue;
        }
        if !was_escaped {
            match ch {
                '"' | '\'' => *quote = Some(ch),
                '\\' => escaped = true,
                '(' => opens += 1,
                ')' if opens > 0 => opens -= 1,
                ')' => closes += 1,
                _ => {}
            }
        }
    }
    (opens, closes)
}

pub(super) fn record_candidate(
    cd_active: bool,
    current: Option<Runtime>,
    direct: bool,
    token: &str,
    found_is_file: bool,
    launch: &mut Launch,
) -> bool {
    if !looks_like_file_path(token) || !found_is_file {
        return false;
    }
    if !cd_active || current.is_some() || has_script_extension(token) {
        launch.script = Some(token.to_string());
        return true;
    }
    if direct && !token.starts_with('/') {
        launch.unreadable.push(token.to_string());
    }
    false
}

pub(super) fn finish_command(mut launch: Launch, outer: &Folder, saw_cd: bool) -> Launch {
    if saw_cd {
        launch.folder = Folder::Unreadable;
    }
    launch.moved(outer)
}

pub(super) fn is_command_prefix(direct: bool, word: &str, unquoted: bool) -> bool {
    if !direct || word.is_empty() {
        return false;
    }
    let trimmed = if unquoted {
        word.trim_start_matches('(')
    } else {
        word
    };
    trimmed.is_empty() || matches!(trimmed, "exec" | "nohup" | "sudo" | "{")
}

pub(super) fn unquoted_token(word: &str, was_quoted: bool, quote: Option<char>) -> &str {
    if was_quoted || quote.is_some() {
        word
    } else {
        word.trim_start_matches('(').trim_end_matches(')')
    }
}
