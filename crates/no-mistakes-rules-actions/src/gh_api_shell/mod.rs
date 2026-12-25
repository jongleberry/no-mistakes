//! Shell and GitHub Actions workflow checks for `gh api` argument safety.

use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Regex;
use std::sync::LazyLock;

mod argv;
mod argv_flags;
mod argv_risk;
pub(crate) mod redirect_words;
mod shell;
mod words;
mod workflow;
mod workflow_helpers;

pub const RULE_ID: &str = "gh-api-argument-safety";

#[derive(Clone, Copy, Default)]
pub struct ShellMessageConfig<'a> {
    pub method_message: Option<&'a str>,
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
            let detail = format!(
                "runs `gh api` in a `{interpreter}` script, which this shell parser cannot check for unquoted path characters"
            );
            diagnostics.unanalyzable(policy, unanalyzable_finding(rel, line, &detail));
        }
        return diagnostics;
    }
    let env = shell::ScanEnv {
        rel,
        base_line: 1,
        place: None,
        policy,
        messages,
    };
    shell::check_script(&env, source, &mut diagnostics);
    diagnostics
}

pub fn check_workflow_yaml(
    rel: &str,
    source: &str,
    action: bool,
    policy: Unanalyzable,
    messages: ShellMessageConfig<'_>,
) -> AnalysisDiagnostics {
    workflow::check_workflow_yaml(rel, source, action, policy, messages)
}

pub(super) fn unanalyzable_finding(file: &str, line: usize, detail: &str) -> RuleFinding {
    let line = line.max(1);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: format!("{file}:{line}: cannot verify gh api arguments ({detail})."),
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
        .unwrap_or("Quote the endpoint path (for example \"repos/owner/repo/issues?page=2\") or pass structured -f/-F fields with an explicit -X/--method.");
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line: line.max(1),
        message: with_message(messages.rule_message.filter(|_| messages.shell_quoting_message.is_none()), format!(
            "{head} passes unquoted `{ch}` in a `gh api` path, which the shell can expand or split. {tail}"
        )),
        import: None,
        target: Some("gh api".to_owned()),
    }
}

pub(super) fn method_finding(
    file: &str,
    line: usize,
    place: Option<&str>,
    messages: ShellMessageConfig<'_>,
) -> RuleFinding {
    let head = match place {
        Some(place) => format!("{file}:{line}: {place}"),
        None => format!("{file}:{line}:"),
    };
    let tail = messages.method_message.unwrap_or(
        "Set an explicit -X/--method when gh api uses field flags (for example -X GET).",
    );
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line: line.max(1),
        message: with_message(
            messages
                .rule_message
                .filter(|_| messages.method_message.is_none()),
            format!("{head} {tail}"),
        ),
        import: None,
        target: Some("missingMethod".to_owned()),
    }
}

pub fn has_shebang(source: &str) -> bool {
    source.trim_start_matches('\u{feff}').starts_with("#!")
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
        Regex::new(r"(?m)(?:^|[;&|(\s])((?:[^\s;&|]*[/\\])?gh(?:\.exe)?)\s+api(?:\s|$|[;&|)])")
            .expect("valid gh api regex")
    });
    let start = GH_API.captures(script)?.get(1)?.start();
    Some(
        script
            .get(..start)
            .unwrap_or(script)
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1,
    )
}

#[cfg(test)]
mod tests;
