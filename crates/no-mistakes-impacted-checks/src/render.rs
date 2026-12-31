use crate::types::{ImpactedChecksReport, WarningRecord};
use anyhow::Result;
use serde::Serialize;

/// Supported output formats for an impacted-checks report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderFormat {
    Json,
    Yml,
    Paths,
    Md,
    Human,
}

/// Render an impacted-checks report in the requested format.
pub fn render<W: WarningRecord + Serialize>(
    report: &ImpactedChecksReport<W>,
    format: RenderFormat,
) -> Result<String> {
    Ok(match format {
        RenderFormat::Json => format!("{}\n", serde_json::to_string(report)?),
        RenderFormat::Yml => serde_yaml::to_string(report)?,
        RenderFormat::Paths => report
            .checks
            .iter()
            .map(|check| format!("{}\n", render_command(check.cwd.as_deref(), &check.command)))
            .collect(),
        RenderFormat::Md => render_text(report, "- "),
        RenderFormat::Human => render_text(report, ""),
    })
}

/// Run a mapped command in a subshell so subsequent commands still start at the root.
pub fn render_command(cwd: Option<&str>, argv: &[String]) -> String {
    in_directory(cwd, shell_join(argv))
}

pub fn in_directory(cwd: Option<&str>, command: String) -> String {
    match cwd {
        Some(dir) => format!("(cd {} && {command})", shell_quote(&format!("./{dir}"))),
        None => command,
    }
}

/// POSIX-quote a single shell argument token when it contains unsafe characters.
pub fn shell_quote(token: &str) -> String {
    let safe = !token.is_empty()
        && token.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '-' | '.' | '/' | ':' | '=' | '@' | ',' | '+')
        });
    if safe {
        token.to_string()
    } else {
        format!("'{}'", token.replace('\'', "'\\''"))
    }
}

/// Join command tokens with POSIX shell quoting so the `paths` output is safe to
/// `eval` even when a file path contains spaces or shell metacharacters.
pub fn shell_join(command: &[String]) -> String {
    command
        .iter()
        .map(|token| shell_quote(token))
        .collect::<Vec<_>>()
        .join(" ")
}

fn render_text<W: WarningRecord>(report: &ImpactedChecksReport<W>, bullet: &str) -> String {
    let mut out = String::new();
    if report.checks.is_empty() {
        out.push_str("No checks for the changed files.\n");
    }
    for check in &report.checks {
        let command = match check.cwd.as_deref() {
            Some(dir) => render_command(Some(dir), &check.command),
            None => check.command.join(" "),
        };
        out.push_str(&format!("{bullet}{command}\n"));
    }
    for warning in &report.warnings {
        let line = match (warning.warning_type(), warning.line()) {
            ("dynamic-resource-path" | "playwright-browser-setting-unreadable", Some(line)) => {
                format!(":{line}")
            }
            _ => String::new(),
        };
        out.push_str(&format!(
            "warning: {}{line}: {}\n",
            warning.file(),
            warning.message()
        ));
    }
    if report.fallback_triggered {
        out.push_str("note: test selection fallback triggered\n");
    }
    for skill in &report.skills {
        let name = &skill.name;
        out.push_str(&format!(
            "{bullet}Rules skill for these changes: {name} — load it if you have it; otherwise run: no-mistakes skill {name}\n"
        ));
    }
    out
}

#[cfg(test)]
mod tests;
