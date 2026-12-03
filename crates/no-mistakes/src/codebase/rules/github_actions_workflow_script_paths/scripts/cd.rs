use super::paths::{is_dynamic_word, resolve_rel_path};
use super::WorkingDir;
use crate::codebase::rules::github_actions_download_integrity::words::{Command, Word};
mod noops;
pub(super) use noops::directory_noop;

pub(super) fn is_directory_command(name: &str, args: &[Word], dynamic: bool) -> bool {
    matches!(name, "cd" | "pushd" | "popd")
        || name == "dirs"
            && args
                .iter()
                .any(|word| word.text == "-c" || is_dynamic_word(word, dynamic))
}

#[derive(Clone, Default, Eq, PartialEq)]
pub(super) struct DirectoryHistory {
    previous: Option<WorkingDir>,
    stack: Vec<WorkingDir>,
}

impl DirectoryHistory {
    pub(super) fn change(
        &mut self,
        name: &str,
        dir: &WorkingDir,
        command: &Command,
        at: usize,
        conditional: bool,
    ) -> WorkingDir {
        if name == "dirs" {
            self.stack.clear();
            return dir.clone();
        }
        if self.apply_noop(name, dir, command, at, conditional) {
            return dir.clone();
        }
        if conditional {
            let unknown = WorkingDir::Dynamic(format!("conditional {name}"));
            self.previous = Some(unknown.clone());
            self.stack.clear();
            return unknown;
        }
        let next = match name {
            "popd"
                if command
                    .words
                    .get(at + 1)
                    .is_some_and(|word| word.text == "-n") =>
            {
                if command.words.get(at + 2).is_none() {
                    self.stack.pop();
                } else {
                    self.stack.clear();
                }
                return dir.clone();
            }
            "popd" => {
                match self
                    .stack
                    .pop()
                    .filter(|_| command.words.get(at + 1).is_none())
                {
                    Some(next) => next,
                    None => {
                        self.stack.clear();
                        self.previous = None;
                        return WorkingDir::Dynamic(name.to_string());
                    }
                }
            }
            "pushd" if command.words.get(at + 1).is_some_and(|w| w.text == "-n") => {
                if command.words.get(at + 2).is_some() {
                    self.stack.clear();
                }
                return dir.clone();
            }
            "pushd" if command.words.get(at + 1).is_some_and(is_stack_rotation) => {
                self.stack.clear();
                WorkingDir::Dynamic(name.to_string())
            }
            "pushd" => {
                let args = match &command.words[at + 1..] {
                    [marker, rest @ ..] if marker.text == "--" => rest,
                    args => args,
                };
                let next = match args {
                    [] => self.stack.pop(),
                    [word] if !is_dynamic_word(word, command.dynamic) => {
                        Some(apply_cd(dir, self.previous.as_ref(), command, at))
                    }
                    _ => None,
                };
                let Some(next) = next else {
                    self.stack.clear();
                    self.previous = None;
                    return WorkingDir::Dynamic(
                        args.first().map_or(name, |arg| &arg.text).to_string(),
                    );
                };
                self.stack.push(dir.clone());
                next
            }
            _ => apply_cd(dir, self.previous.as_ref(), command, at),
        };
        self.previous = Some(dir.clone());
        next
    }
}

fn apply_cd(
    current: &WorkingDir,
    previous: Option<&WorkingDir>,
    command: &Command,
    at: usize,
) -> WorkingDir {
    match cd_operand(command, at) {
        CdOperand::Home => WorkingDir::OutsideRepo,
        CdOperand::Previous => previous
            .cloned()
            .unwrap_or_else(|| WorkingDir::Dynamic("-".to_string())),
        CdOperand::Uncertain(token) => WorkingDir::Dynamic(token),
        CdOperand::Path(raw) => resolve_cd_path(current, &raw),
    }
}

enum CdOperand {
    Home,
    Previous,
    Uncertain(String),
    Path(String),
}

fn cd_operand(command: &Command, at: usize) -> CdOperand {
    let mut idx = at + 1;
    while let Some(word) = command.words.get(idx) {
        let text = word.text.as_str();
        if text == "--" {
            return command
                .words
                .get(idx + 1)
                .map(|next| classify_cd_word(next, command.dynamic))
                .unwrap_or(CdOperand::Home);
        }
        if is_cd_physical_flag(text) {
            idx += 1;
            continue;
        }
        return classify_cd_word(word, command.dynamic);
    }
    CdOperand::Home
}

fn classify_cd_word(word: &Word, command_dynamic: bool) -> CdOperand {
    if is_dynamic_word(word, command_dynamic) {
        return CdOperand::Uncertain(word.text.clone());
    }
    let raw = word.text.trim();
    if raw.is_empty() {
        return CdOperand::Home;
    }
    if raw == "-" {
        return CdOperand::Previous;
    }
    if raw.starts_with('-') {
        return CdOperand::Uncertain(raw.to_string());
    }
    CdOperand::Path(raw.to_string())
}

fn is_cd_physical_flag(text: &str) -> bool {
    let Some(cluster) = text
        .strip_prefix('-')
        .filter(|body| !body.is_empty() && !body.starts_with('-'))
    else {
        return false;
    };
    cluster
        .chars()
        .all(|ch| matches!(ch, 'L' | 'P' | 'e' | '@'))
}

fn resolve_cd_path(current: &WorkingDir, raw: &str) -> WorkingDir {
    if raw.starts_with('/') || raw.starts_with('~') {
        return WorkingDir::OutsideRepo;
    }
    match current {
        WorkingDir::Known(base) => {
            resolve_rel_path(base, raw).map_or(WorkingDir::OutsideRepo, WorkingDir::Known)
        }
        WorkingDir::Dynamic(raw_dir) => WorkingDir::Dynamic(raw_dir.clone()),
        WorkingDir::OutsideRepo if matches!(raw, "." | "./") => WorkingDir::OutsideRepo,
        WorkingDir::OutsideRepo => WorkingDir::Dynamic(raw.to_string()),
    }
}

fn is_stack_rotation(word: &Word) -> bool {
    word.text.strip_prefix(['+', '-']).is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    })
}
