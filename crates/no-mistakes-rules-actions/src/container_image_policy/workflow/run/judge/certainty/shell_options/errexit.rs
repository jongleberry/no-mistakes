//! Scoped runtime `errexit` state in one shell.

use crate::shell_commands::Command;

pub(super) struct ErrexitShell {
    base: bool,
    scopes: Vec<ErrexitScope>,
}

struct ErrexitScope {
    start: usize,
    end: usize,
    enabled: bool,
}

impl Default for ErrexitShell {
    fn default() -> Self {
        Self {
            base: true,
            scopes: Vec::new(),
        }
    }
}

impl ErrexitShell {
    pub(super) fn expire_before(&mut self, position: usize) {
        while self
            .scopes
            .last()
            .is_some_and(|scope| scope.end <= position)
        {
            self.scopes.pop();
        }
    }

    pub(super) fn current(&self) -> bool {
        self.scopes
            .last()
            .map(|scope| scope.enabled)
            .unwrap_or(self.base)
    }

    pub(super) fn write(&mut self, subshell: Option<(usize, usize)>, enabled: bool) {
        let Some((start, end)) = subshell else {
            self.base = enabled;
            return;
        };
        match self.scopes.last_mut() {
            Some(scope) if scope.start == start && scope.end == end => scope.enabled = enabled,
            _ => self.scopes.push(ErrexitScope {
                start,
                end,
                enabled,
            }),
        }
    }
}

/// Whether this `set` command leaves `errexit` enabled. An unreadable option
/// is treated as a possible disable, matching the conservative use of `false`.
pub(super) fn errexit_write(command: &Command) -> Option<bool> {
    let words = super::set_words(command)?;
    let mut write = None;
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        if !word.literal {
            return Some(false);
        }
        let text = word.text();
        if text == "--" || text == "-" || !text.starts_with(['-', '+']) {
            break;
        }
        if text.starts_with("--") {
            index += 1;
            continue;
        }
        let enable = text.starts_with('-');
        let flags = &text[1..];
        let mut consumes_value = false;
        for (at, flag) in flags.char_indices() {
            match flag {
                'e' => write = Some(enable),
                'o' => {
                    let attached = &flags[at + 1..];
                    let value = if attached.is_empty() {
                        consumes_value = true;
                        words.get(index + 1).map(crate::shell_commands::Word::text)
                    } else {
                        Some(attached)
                    };
                    let Some(value) = value else {
                        break;
                    };
                    if words.get(index + 1).is_some_and(|word| !word.literal) && attached.is_empty()
                    {
                        return Some(false);
                    }
                    if value == "errexit" {
                        write = Some(enable);
                    }
                    break;
                }
                _ => {}
            }
        }
        index += 1 + usize::from(consumes_value);
    }
    write
}
