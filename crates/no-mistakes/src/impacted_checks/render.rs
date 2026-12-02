use super::{shell_quote, ImpactedChecksReport};
use crate::cli::Format;
use anyhow::Result;

pub(super) fn render(report: &ImpactedChecksReport, format: Format) -> Result<String> {
    Ok(match format {
        Format::Json => format!("{}\n", serde_json::to_string(report)?),
        Format::Yml => serde_yaml::to_string(report)?,
        Format::Paths => report
            .checks
            .iter()
            .map(|check| format!("{}\n", shell_join(&check.command)))
            .collect(),
        Format::Md => render_text(report, "- "),
        Format::Human => render_text(report, ""),
    })
}

/// Join command tokens with POSIX shell quoting so the `paths` output is safe to
/// `eval` even when a file path contains spaces or shell metacharacters.
fn shell_join(command: &[String]) -> String {
    command
        .iter()
        .map(|token| shell_quote(token))
        .collect::<Vec<_>>()
        .join(" ")
}

fn render_text(report: &ImpactedChecksReport, bullet: &str) -> String {
    let mut out = String::new();
    if report.checks.is_empty() {
        out.push_str("No checks for the changed files.\n");
    }
    for check in &report.checks {
        out.push_str(&format!("{bullet}{}\n", check.command.join(" ")));
    }
    for warning in &report.warnings {
        out.push_str(&format!("warning: {}: {}\n", warning.file, warning.message));
    }
    if report.fallback_triggered {
        out.push_str("note: test selection fallback triggered\n");
    }
    out
}
