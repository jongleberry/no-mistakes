use super::text::{diagnostic_line, site_column, site_message};
use super::SafeText;
use super::{has_literal_baseline_fields, has_literal_finding_fields};
use crate::human_findings::without_location_prefix;
use no_mistakes::codebase::rules::RuleFinding;
use std::fmt::{self, Write};

pub(super) fn print_heading(partial: bool) -> std::io::Result<()> {
    diagnostic_line!("# no-mistakes check");
    if partial {
        diagnostic_line!("Partial check of named files only.");
    }
    Ok(())
}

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

fn format_rule(f: &RuleFinding) -> String {
    let message = without_location_prefix(&f.file, f.line, &f.message);
    let column = message.column.map(|column| format!(":{column}"));
    let location = format!(
        "{}:{}{}",
        MarkdownCode(&f.file),
        f.line,
        column.unwrap_or_default()
    );
    let text = MarkdownText(message.text);
    if has_literal_finding_fields(f) {
        format!("- {location} {} {text}", MarkdownText(&f.rule))
    } else {
        format!("- {location} {} {text}", SafeText(&f.rule))
    }
}

pub(super) fn print_rule(f: &RuleFinding) -> std::io::Result<()> {
    diagnostic_line!("{}", format_rule(f));
    Ok(())
}

fn format_baseline_location(site: &no_mistakes::check_ratchet::BaselineSite) -> String {
    let file = MarkdownCode(&site.file);
    match site.line {
        Some(line) => format!("{file}:{line}"),
        None => file.to_string(),
    }
}

fn format_new_baseline_line(site: &no_mistakes::check_ratchet::BaselineSite) -> String {
    if has_literal_baseline_fields(&site.kind) {
        let detail = MarkdownText(site_message(site));
        return format!(
            "New {} at {}{} — {detail}",
            MarkdownText(&site.kind),
            format_baseline_location(site),
            site_column(site)
        );
    }
    let detail = match site.kind.as_str() {
        "unanalyzable" => {
            "Make the SQL statically recoverable or add a no-mistakes-unanalyzable reason"
        }
        "unproven-query" => "Declare the executor or add a no-mistakes-unanalyzable reason",
        _ => site_message(site),
    };
    format!(
        "New {} at {}{} — {}",
        SafeText(&site.kind),
        SafeText(&super::text::site_location(site)),
        site_column(site),
        MarkdownText(detail)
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
            SafeText(&entry.kind),
            SafeText(&entry.file),
            entry.count
        )
    }
}

fn format_growth_baseline_line(entry: &no_mistakes::check_ratchet::BaselineGrowth) -> String {
    let files = entry
        .files
        .iter()
        .map(|(file, count)| format!("{} +{count}", MarkdownCode(file)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "- Accepted baseline growth: {} +{} ({} -> {}: {files})",
        MarkdownCode(&entry.kind),
        entry.added,
        entry.previous,
        entry.current
    )
}

pub(super) fn print_baseline(
    report: &no_mistakes::check_ratchet::BaselineReport,
) -> std::io::Result<()> {
    if report.baseline_updated {
        diagnostic_line!("Updated check baseline {}", SafeText(&report.baseline_file));
    }
    for entry in &report.growth {
        diagnostic_line!("{}", format_growth_baseline_line(entry));
    }
    for site in &report.new {
        diagnostic_line!("{}", format_new_baseline_line(site));
    }
    for movement in &report.complexity_moves {
        diagnostic_line!("{}", SafeText(&movement.diagnostic()));
    }
    for entry in report.stale_without_moves() {
        diagnostic_line!("{}", format_stale_baseline_line(entry));
    }
    Ok(())
}

pub(super) fn print_skipped(results: &crate::check_runner::CheckResults) -> std::io::Result<()> {
    use std::io::Write as _;
    if !results.skipped_rules.is_empty() {
        writeln!(std::io::stdout(), "## skippedRules")?;
        for entry in &results.skipped_rules {
            writeln!(
                std::io::stdout(),
                "- `{}` ({})",
                super::text::skipped_rule_label(entry),
                entry.selector
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
