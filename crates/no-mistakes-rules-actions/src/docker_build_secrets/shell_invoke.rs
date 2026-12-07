use super::shell_args::unquote;
use super::shell_build::{check_script_with_dir, ShellScanCtx};
use crate::workflow_script_paths::scripts::resolve_rel_path;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

const MAX_INLINE_CMD_DEPTH: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DirState {
    Relative(String),
    Unknown,
}

impl DirState {
    pub(super) fn root() -> Self {
        Self::Relative(String::new())
    }

    pub(super) fn join(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::Unknown
        }
    }

    pub(super) fn step(self, dir: &str) -> Self {
        let Self::Relative(base) = self else {
            return Self::Unknown;
        };
        if dir.is_empty()
            || dir == "-"
            || dir.starts_with('/')
            || dir.starts_with('~')
            || dir.contains('$')
        {
            return Self::Unknown;
        }
        resolve_rel_path(&base, dir).map_or(Self::Unknown, Self::Relative)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InvokedScript {
    pub(crate) dir: String,
    pub(crate) token: String,
}

pub(super) enum ShellInvocation<'a> {
    Script(&'a str),
    InlineCommand { source: &'a str, row: usize },
}

pub(super) fn parse_cd_target<'a>(words: &'a [(&'a str, usize)]) -> Option<&'a str> {
    let &(cmd, _) = words.first()?;
    if unquote(cmd) != "cd" {
        return None;
    }
    let mut i = 1;
    while i < words.len() {
        let word = unquote(words[i].0);
        if word == "--" {
            return Some(words.get(i + 1).map_or("", |(w, _)| unquote(w)));
        }
        if word == "-" {
            return Some("-");
        }
        if word.starts_with('-')
            && word[1..]
                .bytes()
                .all(|b| matches!(b, b'L' | b'P' | b'e' | b'@'))
        {
            i += 1;
            continue;
        }
        return Some(word);
    }
    Some("")
}

pub(super) fn parse_shell_invocation<'a>(
    words: &'a [(&'a str, usize)],
) -> Option<ShellInvocation<'a>> {
    let &(cmd, _) = words.first()?;
    let cmd_clean = unquote(cmd);
    let base = cmd_clean.rsplit('/').next().unwrap_or(cmd_clean);
    if matches!(base, "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh") {
        return parse_posix_shell_args(&words[1..]);
    }
    if base == "source" || cmd_clean == "." {
        let idx = usize::from(words.get(1).is_some_and(|(w, _)| unquote(w) == "--")) + 1;
        let arg = unquote(words.get(idx)?.0);
        return (!arg.contains('$')).then_some(ShellInvocation::Script(arg));
    }
    (cmd_clean.starts_with("./") || cmd_clean.ends_with(".sh"))
        .then_some(ShellInvocation::Script(cmd_clean))
        .filter(|_| !cmd_clean.contains('$'))
}

fn parse_posix_shell_args<'a>(args: &'a [(&'a str, usize)]) -> Option<ShellInvocation<'a>> {
    let mut i = 0;
    let mut inline_cmd = false;
    let mut stop_opts = false;
    while i < args.len() {
        let (raw, row) = args[i];
        let word = unquote(raw);
        if !stop_opts && matches!(word, "--" | "-") {
            stop_opts = true;
            i += 1;
            continue;
        }
        if !stop_opts && matches!(word, "--rcfile" | "--init-file") {
            i += 2;
            continue;
        }
        if !stop_opts && word.starts_with("--") {
            i += 1;
            continue;
        }
        if !stop_opts && word.len() > 1 && (word.starts_with('-') || word.starts_with('+')) {
            let flags = &word[1..];
            if word.starts_with('-') && flags.contains('c') {
                inline_cmd = true;
            }
            i += if flags.ends_with('o') || flags.ends_with('O') {
                2
            } else {
                1
            };
            continue;
        }
        if inline_cmd {
            return Some(ShellInvocation::InlineCommand { source: word, row });
        }
        return (!word.contains('$')).then_some(ShellInvocation::Script(word));
    }
    None
}

pub(super) fn handle_shell_invocation(
    ctx: &ShellScanCtx<'_>,
    words: &[(&str, usize)],
    cmd_dir: DirState,
    cmd_row: usize,
    depth: usize,
    diagnostics: &mut AnalysisDiagnostics,
    invoked: &mut Vec<InvokedScript>,
) {
    match parse_shell_invocation(words) {
        Some(ShellInvocation::InlineCommand { source, row }) => {
            if depth >= MAX_INLINE_CMD_DEPTH {
                ctx.report_unresolved(
                    ctx.base_line + row,
                    "nested shell -c command exceeds maximum depth",
                    diagnostics,
                );
                return;
            }
            let nested_ctx = ShellScanCtx {
                base_line: ctx.base_line + row,
                ..*ctx
            };
            check_script_with_dir(
                &nested_ctx,
                source,
                cmd_dir,
                depth + 1,
                diagnostics,
                invoked,
            );
        }
        Some(ShellInvocation::Script(token)) => match cmd_dir {
            DirState::Relative(rel_dir) => invoked.push(InvokedScript {
                dir: rel_dir,
                token: token.to_owned(),
            }),
            DirState::Unknown => ctx.report_unresolved(
                ctx.base_line + cmd_row,
                "cannot resolve script path after dynamic or non-relative directory change",
                diagnostics,
            ),
        },
        None => {}
    }
}

#[cfg(test)]
mod tests;
