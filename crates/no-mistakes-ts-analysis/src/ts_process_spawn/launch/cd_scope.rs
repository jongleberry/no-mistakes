//! Tracks `cd` and `pushd` across shell commands, scoped to the `(...)` group
//! that contains it.

pub(super) struct CdScope {
    active: bool,
    pending: bool,
    command_start: bool,
    skip_args: bool,
    stack: Vec<bool>,
    closed: usize,
}

impl CdScope {
    pub(super) fn new() -> Self {
        Self {
            active: false,
            pending: false,
            command_start: true,
            skip_args: false,
            stack: Vec::new(),
            closed: 0,
        }
    }

    pub(super) fn active(&self) -> bool {
        self.active
    }

    pub(super) fn observe(
        &mut self,
        word: &str,
        was_quoted: bool,
        now_quoted: bool,
        sub: bool,
    ) -> bool {
        if !sub {
            if !was_quoted {
                let opens = word.bytes().take_while(|&b| b == b'(').count();
                for _ in 0..opens {
                    self.stack.push(self.active);
                }
            }
            if !now_quoted {
                self.closed += word.bytes().rev().take_while(|&b| b == b')').count();
            }
        }
        if starts_dir_change(word, &mut self.command_start) {
            self.pending = true;
            self.skip_args = true;
        }
        self.skip_args
    }

    pub(super) fn end_command(&mut self) {
        self.active |= self.pending;
        for _ in 0..self.closed {
            if let Some(prev) = self.stack.pop() {
                self.active = prev;
            }
        }
        self.pending = false;
        self.closed = 0;
        self.command_start = true;
        self.skip_args = false;
    }
}

fn starts_dir_change(word: &str, command_start: &mut bool) -> bool {
    if !*command_start {
        return false;
    }
    let trimmed = word.trim_start_matches(['(', '{']);
    if trimmed.is_empty()
        || word.contains('=')
        || matches!(
            trimmed,
            "then" | "do" | "else" | "elif" | "if" | "while" | "until"
        )
    {
        return false;
    }
    *command_start = false;
    matches!(trimmed, "cd" | "pushd")
}
