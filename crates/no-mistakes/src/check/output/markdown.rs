use super::text::diagnostic_line;
use super::SafeText;
use no_mistakes::codebase::rules::{
    test_no_duplicate_bodies, RuleFinding, GITHUB_ACTIONS_RUNNER_POLICY,
};
use std::fmt::{self, Write};

pub(super) struct MarkdownText<'a>(pub(super) &'a str);
pub(super) struct MarkdownCode<'a>(pub(super) &'a str);

impl fmt::Display for MarkdownText<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in SafeText(self.0).to_string().chars() {
            if character == '&' {
                formatter.write_str("&amp;")?;
            } else {
                if matches!(
                    character,
                    '\\' | '['
                        | ']'
                        | '('
                        | ')'
                        | '<'
                        | '>'
                        | '*'
                        | '_'
                        | '~'
                        | '`'
                        | '!'
                        | '#'
                        | '|'
                        | ':'
                        | '.'
                        | '$'
                ) {
                    formatter.write_char('\\')?;
                }
                formatter.write_char(character)?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for MarkdownCode<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = SafeText(self.0).to_string();
        let max_ticks = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(max_ticks + 1);
        let pad = text.starts_with('`')
            || text.ends_with('`')
            || (text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty());
        let padding = if pad { " " } else { "" };
        write!(formatter, "{fence}{padding}{text}{padding}{fence}")
    }
}

pub(super) fn print_rule(f: &RuleFinding) {
    if matches!(
        f.rule.as_str(),
        GITHUB_ACTIONS_RUNNER_POLICY | test_no_duplicate_bodies::RULE_ID
    ) {
        diagnostic_line!(
            "- {}:{} {} {}",
            MarkdownCode(&f.file),
            f.line,
            MarkdownText(&f.rule),
            MarkdownText(&f.message)
        );
    } else {
        diagnostic_line!(
            "- {}:{} {} {}",
            MarkdownCode(&f.file),
            f.line,
            f.rule,
            f.message
        );
    }
}

fn format_baseline_location(site: &no_mistakes::check_ratchet::BaselineSite) -> String {
    let file = MarkdownCode(&site.file);
    match site.line {
        Some(line) => format!("{file}:{line}"),
        None => file.to_string(),
    }
}

fn has_literal_baseline_fields(kind: &str) -> bool {
    matches!(
        kind.strip_prefix("advisory:"),
        Some(GITHUB_ACTIONS_RUNNER_POLICY | test_no_duplicate_bodies::RULE_ID)
    )
}

fn format_new_baseline_line(site: &no_mistakes::check_ratchet::BaselineSite) -> String {
    if has_literal_baseline_fields(&site.kind) {
        let detail = MarkdownText(site.message.as_deref().unwrap_or_default());
        return format!(
            "New {} at {} — {detail}",
            MarkdownText(&site.kind),
            format_baseline_location(site)
        );
    }
    let detail = match site.kind.as_str() {
        "unanalyzable" => {
            "Make the SQL statically recoverable or add a no-mistakes-unanalyzable reason"
        }
        "unproven-query" => "Declare the executor or add a no-mistakes-unanalyzable reason",
        _ => site.message.as_deref().unwrap_or_default(),
    };
    format!(
        "New {} at {} — {detail}",
        site.kind,
        super::text::site_location(site)
    )
}

fn format_stale_baseline_line(entry: &no_mistakes::check_ratchet::BaselineEntry) -> String {
    if has_literal_baseline_fields(&entry.kind) {
        format!(
            "Stale {} in {} ({}); prune with no-mistakes check --write-baseline",
            MarkdownText(&entry.kind),
            MarkdownCode(&entry.file),
            entry.count
        )
    } else {
        format!(
            "Stale {} in {} ({}); prune with no-mistakes check --write-baseline",
            entry.kind, entry.file, entry.count
        )
    }
}

pub(super) fn print_baseline(report: &no_mistakes::check_ratchet::BaselineReport) {
    if report.baseline_updated {
        diagnostic_line!("Updated check baseline {}", report.baseline_file);
    }
    for site in &report.new {
        diagnostic_line!("{}", format_new_baseline_line(site));
    }
    for entry in &report.stale {
        diagnostic_line!("{}", format_stale_baseline_line(entry));
    }
}

#[cfg(test)]
mod tests;
