//! Shell and GitHub Actions workflow quoting checks for `gh api` paths.

use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Regex;
use std::sync::LazyLock;

mod argv;
mod argv_risk;
mod shell;
mod shell_dir;
mod words;
mod workflow;
mod workflow_helpers;
mod workflow_scripts;

pub const RULE_ID: &str = "gh-api-argument-safety";

pub enum ActionScriptRef {
    Found(String),
    Unreadable(String),
    Missing,
}

#[derive(Clone, Copy, Default)]
pub struct ShellMessageConfig<'a> {
    pub shell_quoting_message: Option<&'a str>,
    pub rule_message: Option<&'a str>,
}

pub fn check_shell_source(
    rel: &str,
    source: &str,
    policy: Unanalyzable,
    messages: ShellMessageConfig<'_>,
) -> AnalysisDiagnostics {
    let source = source.trim_start_matches('\u{feff}');
    let mut diagnostics = AnalysisDiagnostics::default();
    if let Some(interpreter) = non_posix_shebang(source) {
        if let Some(line) = find_gh_api_line(source) {
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(
                    rel,
                    line,
                    &format!(
                        "runs `gh api` in a `{interpreter}` script, which this shell parser cannot check for unquoted path metacharacters"
                    ),
                ),
            );
        }
        return diagnostics;
    }
    let mut invoked = Vec::new();
    shell::check_script(
        &shell::ScanEnv {
            rel,
            base_line: 1,
            place: None,
            policy,
            messages,
        },
        source,
        shell::DirState::root(),
        0,
        &mut diagnostics,
        &mut invoked,
    );
    diagnostics
}

pub fn check_workflow_yaml(
    rel: &str,
    source: &str,
    action: bool,
    policy: Unanalyzable,
    messages: ShellMessageConfig<'_>,
    load_script: &dyn Fn(&str) -> ActionScriptRef,
) -> AnalysisDiagnostics {
    workflow::check_workflow_yaml(rel, source, action, policy, messages, load_script)
}

pub(super) fn unanalyzable_finding(file: &str, line: usize, detail: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line: line.max(1),
        message: format!(
            "{file}:{}: cannot verify gh api shell quoting ({detail}).",
            line.max(1)
        ),
        import: None,
        target: Some("unanalyzable".to_owned()),
    }
}

pub(super) fn quoting_finding(
    file: &str,
    line: usize,
    place: Option<&str>,
    ch: char,
    messages: ShellMessageConfig<'_>,
) -> RuleFinding {
    let head = match place {
        Some(place) => format!("{file}:{line}: {place}"),
        None => format!("{file}:{line}:"),
    };
    let tail = messages
        .shell_quoting_message
        .or(messages.rule_message)
        .unwrap_or("Quote the endpoint path (for example \"repos/owner/repo/issues?page=2\") or pass structured -f/-F fields with an explicit -X/--method.");
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line: line.max(1),
        message: format!(
            "{head} passes unquoted `{ch}` in a `gh api` path, which the shell can expand or split. {tail}"
        ),
        import: None,
        target: Some("gh api".to_owned()),
    }
}

fn non_posix_shebang(source: &str) -> Option<&str> {
    let first = source.lines().next()?.strip_prefix("#!")?.trim();
    let mut parts = first.split_whitespace();
    let exe = parts.next()?;
    let base = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    let interp = if base == "env" {
        parts
            .find(|part| !part.starts_with('-'))
            .map(|part| part.rsplit(['/', '\\']).next().unwrap_or(part))?
    } else {
        base
    };
    let clean = interp
        .strip_suffix(".exe")
        .or_else(|| interp.strip_suffix(".EXE"))
        .unwrap_or(interp);
    (!matches!(clean, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh")).then_some(clean)
}

pub(super) fn find_gh_api_line(script: &str) -> Option<usize> {
    static GH_API: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)(?:^|[;&|(\s])(?:[^\s;&|]*[/\\])?gh(?:\.exe)?\s+api(?:\s|$|[;&|)])")
            .expect("valid gh api regex")
    });
    let matched = GH_API.find(script)?;
    Some(
        script[..matched.start()]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1,
    )
}

#[cfg(test)]
mod tests;
