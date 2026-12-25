use super::super::flags::{basename, is_assign};
use super::super::shell::Word;
use super::wrappers::{skip_adjusted, skip_xargs};
use crate::launchers::wrappers::{env_split_string, read_wrappers, WrapperOutcome, WrapperWord};

const LEADING: &[&str] = &[
    "if", "then", "elif", "else", "do", "while", "until", "!", "{", "(", "setsid",
];

pub(crate) enum PrefixResult<'a> {
    Command {
        index: usize,
        changed_dir: bool,
    },
    NoCommand,
    Unread {
        wrapper: &'static str,
        token: &'a str,
        line: usize,
        token_index: usize,
    },
}

pub(crate) fn command_text(text: &str) -> &str {
    text.trim_start_matches('(').trim_end_matches(')')
}

pub(crate) fn skip_prefix(words: &[Word]) -> PrefixResult<'_> {
    let mut index = 0;
    let mut changed_dir = false;
    while let Some(word) = words.get(index) {
        let text = command_text(&word.text);
        if text.is_empty() || is_assign(&word.text) || is_assign(text) || LEADING.contains(&text) {
            index += 1;
            continue;
        }
        let wrapper_words: Vec<_> = words[index..]
            .iter()
            .enumerate()
            .map(|(offset, w)| WrapperWord {
                text: if offset == 0 {
                    command_text(&w.text)
                } else {
                    &w.text
                },
                dynamic: w.dynamic,
                may_split: w.may_split,
            })
            .collect();
        match read_wrappers(&wrapper_words) {
            WrapperOutcome::NoCommand => return PrefixResult::NoCommand,
            WrapperOutcome::Unread(u) => {
                let token_index = index + u.token_index;
                return PrefixResult::Unread {
                    wrapper: u.wrapper,
                    token: words[token_index].text.as_str(),
                    line: words[token_index].line,
                    token_index,
                };
            }
            WrapperOutcome::Command(w) if w.command_index > 0 => {
                changed_dir |= !w.folders.is_empty();
                index += w.command_index;
                continue;
            }
            WrapperOutcome::Command(_) => {}
        }
        if matches!(text, "timeout" | "nice" | "stdbuf") {
            index = skip_adjusted(words, index + 1);
            continue;
        }
        if text == "xargs" {
            index = skip_xargs(words, index + 1);
            continue;
        }
        break;
    }
    PrefixResult::Command { index, changed_dir }
}

pub(crate) fn unread_hides_target(
    words: &[Word],
    token_index: usize,
    wrapper: &str,
    token: &str,
    include_dynamic: bool,
) -> bool {
    if wrapper == "env" && env_split_string(token).is_some() {
        return true;
    }
    let start = if words[token_index].dynamic {
        token_index
    } else {
        token_index + 1
    };
    words[start..].iter().any(|word| {
        (include_dynamic
            && (word.dynamic || word.text.contains(['$', '`']) || word.text.contains("${{")))
            || matches!(
                basename(command_text(&word.text)),
                "docker"
                    | "podman"
                    | "nerdctl"
                    | "bash"
                    | "sh"
                    | "zsh"
                    | "eval"
                    | "env"
                    | "sudo"
                    | "nohup"
                    | "exec"
                    | "time"
                    | "command"
                    | "builtin"
                    | "timeout"
                    | "nice"
                    | "xargs"
                    | "stdbuf"
                    | "setsid"
            )
    })
}

/// Docker client globals sit between `docker` and `run` / `create`.
pub(crate) fn skip_globals(words: &[Word], mut index: usize) -> usize {
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        let (flag, inline) = text
            .split_once('=')
            .map(|(name, value)| (name, Some(value)))
            .unwrap_or((text, None));
        if matches!(flag, "-D" | "--debug" | "--tls" | "--tlsverify") {
            index += 1;
            continue;
        }
        if !matches!(
            flag,
            "--context"
                | "-c"
                | "--host"
                | "-H"
                | "--config"
                | "--log-level"
                | "-l"
                | "--tlscacert"
                | "--tlscert"
                | "--tlskey"
        ) {
            break;
        }
        index += 1;
        if inline.is_none() && words.get(index).is_some() {
            index += 1;
        }
    }
    index
}
