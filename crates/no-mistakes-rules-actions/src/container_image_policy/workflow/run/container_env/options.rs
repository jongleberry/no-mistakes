//! Docker option arities applied while collecting container environment overrides.

use super::apply_assignment;
use crate::shell_commands::Command;
use no_mistakes_actions_engine::docker_flags::{long_arg, short_kind};
use rustc_hash::FxHashMap;

pub(super) struct Scanner<'a> {
    env: &'a mut FxHashMap<String, String>,
    expansion_env: &'a FxHashMap<String, String>,
    command: &'a Command,
    end: usize,
    original: &'a str,
    unknown: &'a mut bool,
}

impl<'a> Scanner<'a> {
    pub(super) fn new(
        env: &'a mut FxHashMap<String, String>,
        expansion_env: &'a FxHashMap<String, String>,
        command: &'a Command,
        end: usize,
        original: &'a str,
        unknown: &'a mut bool,
    ) -> Self {
        Self {
            env,
            expansion_env,
            command,
            end,
            original,
            unknown,
        }
    }

    pub(super) fn long_width(&mut self, index: usize) -> usize {
        let text = self.command.words[index].text();
        let (raw, inline) = text
            .split_once('=')
            .map_or((text, None), |(name, value)| (name, Some(value)));
        let name = raw.trim_start_matches('-');
        match name {
            "env" => self.env_width(index, inline),
            "env-file" => {
                *self.unknown = true;
                usize::from(inline.is_none()) + 1
            }
            _ => {
                let takes = match name {
                    "debug" | "version" => Some(false),
                    _ => long_arg(name),
                };
                let Some(takes) = takes else {
                    *self.unknown = true;
                    return 1;
                };
                usize::from(takes && inline.is_none()) + 1
            }
        }
    }

    pub(super) fn short_width(&mut self, index: usize) -> usize {
        let text = self.command.words[index].text();
        let cluster = &text[1..];
        for (at, flag) in cluster.char_indices() {
            let takes = match flag {
                'D' => Some(false),
                'H' => Some(true),
                _ => short_kind(flag),
            };
            let Some(takes) = takes else {
                *self.unknown = true;
                return 1;
            };
            if !takes {
                continue;
            }
            let inline_start = at + flag.len_utf8();
            let inline = cluster
                .get(inline_start..)
                .filter(|value| !value.is_empty());
            if flag == 'e' {
                self.env_width(index, inline);
            }
            return usize::from(inline.is_none()) + 1;
        }
        1
    }

    fn env_width(&mut self, index: usize, inline: Option<&str>) -> usize {
        if let Some(inline) = inline {
            self.apply_assignment(index, inline);
            return 1;
        }
        if index + 1 >= self.end {
            *self.unknown = true;
            return 1;
        }
        let assignment_index = index + 1;
        let decoded = self.command.words[assignment_index].text();
        self.apply_assignment(assignment_index, decoded);
        2
    }

    fn apply_assignment(&mut self, word_index: usize, decoded: &str) {
        apply_assignment(
            self.env,
            self.expansion_env,
            self.command,
            word_index,
            decoded,
            self.original,
            self.unknown,
        );
    }
}
