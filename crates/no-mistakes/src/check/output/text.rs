use super::SafeText;
use crate::human_findings::{without_location_prefix, MessageWithoutLocation};
use std::borrow::Cow;
use std::io::Write as _;

macro_rules! diagnostic_line {
    ($($args:tt)*) => {
        $crate::check::output::text::print(format_args!($($args)*))?
    };
}
pub(super) use diagnostic_line;

pub(super) fn print(args: std::fmt::Arguments<'_>) -> std::io::Result<()> {
    let line = args.to_string();
    writeln!(std::io::stdout(), "{}", escaped(&line))?;
    Ok(())
}

pub(super) fn usable_path(path: &str) -> Cow<'_, str> {
    if path.trim_start().starts_with("::") {
        Cow::Owned(escaped(&format!("./{path}")).into_owned())
    } else {
        escaped(path)
    }
}

pub(super) fn escaped(line: &str) -> Cow<'_, str> {
    let trimmed = line.trim_start();
    let command = trimmed
        .starts_with("::")
        .then_some(line.len() - trimmed.len());
    if !line.contains(escape_required)
        && command.is_none()
        && !no_mistakes::text::contains_workflow_command_prefix(line)
    {
        return Cow::Borrowed(line);
    }
    let mut output = String::with_capacity(line.len());
    for (index, character) in line.char_indices() {
        if command == Some(index) {
            output.push_str(r"\u{3a}");
        } else if no_mistakes::text::starts_with_workflow_command_prefix(&line[index..]) {
            output.push_str(r"\u{23}");
        } else if escape_required(character) {
            output.extend(character.escape_default());
        } else {
            output.push(character);
        }
    }
    Cow::Owned(output)
}

fn escape_required(character: char) -> bool {
    no_mistakes::text::should_escape(character)
}

pub(super) fn site_location(
    site: &no_mistakes::check_ratchet::BaselineSite,
) -> std::borrow::Cow<'_, str> {
    match site.line {
        Some(line) => std::borrow::Cow::Owned(format!("{}:{line}", site.file)),
        None => std::borrow::Cow::Borrowed(&site.file),
    }
}

fn site_parts(site: &no_mistakes::check_ratchet::BaselineSite) -> MessageWithoutLocation<'_> {
    let message = site.message.as_deref().unwrap_or_default();
    without_location_prefix(&site.file, site.line.unwrap_or_default(), message)
}

/// The message of a new baseline row, without the location the row already shows.
pub(super) fn site_message(site: &no_mistakes::check_ratchet::BaselineSite) -> &str {
    site_parts(site).text
}

/// `:column` for the end of a row's location, when its message gives one. The
/// paths format stays `file:line`, so `site_location` leaves it out.
pub(super) fn site_column(site: &no_mistakes::check_ratchet::BaselineSite) -> String {
    site_parts(site)
        .column
        .map_or_else(String::new, |column| format!(":{column}"))
}

pub(super) fn print_baseline(
    report: &no_mistakes::check_ratchet::BaselineReport,
) -> std::io::Result<()> {
    if report.baseline_updated {
        diagnostic_line!("Updated check baseline {}", SafeText(&report.baseline_file));
    }
    for entry in &report.growth {
        let files = entry
            .files
            .iter()
            .map(|(file, count)| format!("{} +{count}", SafeText(file)))
            .collect::<Vec<_>>()
            .join(", ");
        diagnostic_line!(
            "Accepted baseline growth: {} +{} ({} -> {}: {files})",
            SafeText(&entry.kind),
            entry.added,
            entry.previous,
            entry.current
        );
    }
    for site in &report.new {
        let detail = match site.kind.as_str() {
            "unanalyzable" => {
                "Make the SQL statically recoverable or add a no-mistakes-unanalyzable reason"
            }
            "unproven-query" => "Declare the executor or add a no-mistakes-unanalyzable reason",
            _ => site_message(site),
        };
        diagnostic_line!(
            "New {} at {}{} — {}",
            SafeText(&site.kind),
            SafeText(&site_location(site)),
            site_column(site),
            SafeText(detail)
        );
    }
    for movement in &report.complexity_moves {
        diagnostic_line!("{}", SafeText(&movement.diagnostic()));
    }
    for entry in report.stale_without_moves() {
        diagnostic_line!(
            "Stale {} in {} ({}); prune with no-mistakes check --write-baseline",
            SafeText(&entry.kind),
            SafeText(&entry.file),
            entry.count
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;

pub(super) fn print_skipped_rules_human(
    skipped: &[no_mistakes::codebase::rules::rule_selectors::SkippedRule],
) -> std::io::Result<()> {
    if skipped.is_empty() {
        return Ok(());
    }
    use no_mistakes::codebase::rules::rule_selectors::SkippedRuleReason;
    let noun = if skipped.len() == 1 { "rule" } else { "rules" };
    let mut selectors = Vec::new();
    for entry in skipped {
        let kind = match entry.reason {
            SkippedRuleReason::RequiresFullCheck | SkippedRuleReason::OutsideFileSelection => {
                "files"
            }
            SkippedRuleReason::MatchedSkip => "skip",
            SkippedRuleReason::ExcludedByOnly => "only",
        };
        let label = format!("{kind}: {}", entry.selector);
        if !selectors.contains(&label) {
            selectors.push(label);
        }
    }
    let rules = skipped
        .iter()
        .map(skipped_rule_label)
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(
        std::io::stdout(),
        "skipped {} {noun} ({}): {rules}",
        skipped.len(),
        selectors.join("; ")
    )?;
    Ok(())
}

pub(super) fn skipped_rule_label(
    entry: &no_mistakes::codebase::rules::rule_selectors::SkippedRule,
) -> String {
    match entry.application_index {
        Some(index) => format!("{}#{index}", entry.rule),
        None => entry.rule.clone(),
    }
}
