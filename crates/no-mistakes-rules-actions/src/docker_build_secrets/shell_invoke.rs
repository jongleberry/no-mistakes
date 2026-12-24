mod dir_state;
mod posix_args;

use super::shell_args::unquote;
use super::shell_build::{check_script_with_dir, ShellScanCtx};
use super::shell_walk::constants::ResolvedDir;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub(super) use dir_state::DirState;
use posix_args::parse_posix_shell_args;

const MAX_INLINE_CMD_DEPTH: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InvokedScript {
    pub(crate) dir: String,
    pub(crate) from_root: bool,
    /// The call follows a directory change that cannot be read, so relative
    /// paths inside the script cannot be resolved.
    pub(crate) unknown_dir: bool,
    pub(crate) sourced: bool,
    pub(crate) token: String,
    /// The script's repository path, when `token` names it through a variable
    /// or a script-relative folder.
    pub(crate) target: Option<String>,
}

pub(super) enum ShellInvocation<'a> {
    Script {
        token: &'a str,
        index: usize,
        sourced: bool,
    },
    InlineCommand {
        source: &'a str,
        row: usize,
    },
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
        let index = usize::from(words.get(1).is_some_and(|(w, _)| unquote(w) == "--")) + 1;
        let token = unquote(words.get(index)?.0);
        return Some(ShellInvocation::Script {
            token,
            index,
            sourced: true,
        });
    }
    (cmd_clean.starts_with("./") || cmd_clean.ends_with(".sh")).then_some(ShellInvocation::Script {
        token: cmd_clean,
        index: 0,
        sourced: false,
    })
}

/// Where a command is, and how to read the path one of its words names.
pub(super) struct Site<'a> {
    pub(super) row: usize,
    pub(super) resolve: &'a dyn Fn(usize) -> Option<ResolvedDir>,
}

pub(super) fn handle_shell_invocation(
    ctx: &ShellScanCtx<'_>,
    words: &[(&str, usize)],
    cmd_dir: DirState,
    site: Site<'_>,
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
                script_origin: None,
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
        Some(ShellInvocation::Script {
            token,
            index,
            sourced,
        }) => {
            let mut token = token.to_owned();
            let mut target = None;
            if token.contains('$') {
                match (site.resolve)(index) {
                    Some(ResolvedDir::Relative(path)) => token = path,
                    Some(ResolvedDir::RepoRoot(path)) => target = Some(path),
                    None => return,
                }
            }
            let (dir, from_root, unknown_dir) = match cmd_dir {
                DirState::Relative(dir) => (dir, false, false),
                DirState::RepoRoot(dir) => (dir, true, false),
                // The script's own path does not depend on the folder.
                DirState::Unknown if target.is_some() => (String::new(), false, true),
                DirState::Unknown => {
                    ctx.report_unresolved(
                        ctx.base_line + site.row,
                        "cannot resolve script path after dynamic or non-relative directory change",
                        diagnostics,
                    );
                    return;
                }
            };
            invoked.push(InvokedScript {
                dir,
                from_root,
                unknown_dir,
                sourced,
                token,
                target,
            });
        }
        None => {}
    }
}

#[cfg(test)]
mod tests;
