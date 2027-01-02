use super::text::{diagnostic_line, print_baseline, print_skipped_rules_human};
use super::SafeText;
use crate::check_runner::{self, CheckResults};
use crate::human_findings::{
    group_by, locations_preview_with_inventory, outcome_summary, without_location_prefix,
};
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::integration_tests::IntegrationFinding;
use no_mistakes::queue::CheckFinding;
use no_mistakes::react_traits;
use std::io::Write as _;
mod advisory;
mod counts;
mod parse_gaps;
mod queries;
mod unique_exports;

pub(super) fn print_check_human(results: &CheckResults) -> std::io::Result<()> {
    if results.partial {
        diagnostic_line!("Partial check of named files only. Run the full check before merging.");
    }
    let queries = queries::Groups::new(results);
    let blocking =
        counts::blocking_count(results) - results.rules.len() + queries.count(&results.rules, true);
    let advisories = queries.count(&results.advisories, false);
    let failed = blocking > 0
        || results.has_blocking_incomplete()
        || results.warnings.len() > results.analysis_warning_count;
    if blocking > 0 {
        diagnostic_line!("blocking findings ({blocking}):");
    }
    if !results.react.is_empty() {
        std::io::stdout()
            .write_all(react_traits::report::text::render_violations(&results.react).as_bytes())?;
    }
    print_queue_human(&results.queues)?;
    let mut gaps = parse_gaps::Groups::new(results);
    print_blocking_rules(&results.rules, &mut gaps, &queries)?;
    print_integration_human(&results.integration)?;
    unique_exports::print(&results.codebase)?;
    if let Some(report) = &results.baseline_ratchet {
        print_baseline(report)?;
    }
    if advisories > 0 {
        diagnostic_line!("advisories ({advisories}):");
        queries.print(false)?;
        if gaps.mixed > 0 {
            diagnostic_line!("  {} shown with blocking SQL statements above", gaps.mixed);
        }
    }
    print_advisories_human(
        &results.advisories,
        &mut gaps,
        &queries,
        results.postgres_lock_inventory_configured_once,
    )?;
    if results.partial {
        for entry in &results.skipped_rules {
            diagnostic_line!(
                "skipped {} ({})",
                super::text::skipped_rule_label(entry),
                entry.selector
            );
        }
    } else {
        print_skipped_rules_human(&results.skipped_rules)?;
    }
    print_skill_pointers(results)?;
    if failed
        || advisories > 0
        || counts::has_baseline_output(results)
        || !results.skipped_rules.is_empty()
    {
        let label = if results.partial {
            "partial check"
        } else {
            "check"
        };
        diagnostic_line!("{}", outcome_summary(label, failed, blocking, advisories));
    }
    Ok(())
}

fn print_skill_pointers(results: &CheckResults) -> std::io::Result<()> {
    for skill in check_runner::skills(results) {
        let name = &skill.name;
        diagnostic_line!(
            "Rules skill for these findings: {name} — load it if you have it; otherwise run: no-mistakes skill {name}"
        );
    }
    Ok(())
}

fn print_queue_human(findings: &[CheckFinding]) -> std::io::Result<()> {
    for f in findings {
        diagnostic_line!(
            "{}[{}] {}:{} {}",
            f.kind,
            f.job.as_deref().unwrap_or("*"),
            f.file,
            f.line,
            f.message
        );
    }
    Ok(())
}

fn print_rule(f: &RuleFinding, advisory: bool) -> std::io::Result<()> {
    let severity = if advisory { "advisory " } else { "" };
    diagnostic_line!(
        "{severity}{} {} {}",
        SafeText(&f.rule),
        rule_location(f),
        SafeText(message_text(f))
    );
    Ok(())
}

fn rule_location(f: &RuleFinding) -> String {
    let file = SafeText(&f.file);
    match without_location_prefix(&f.file, f.line, &f.message).column {
        Some(column) => format!("{file}:{}:{column}", f.line),
        None => format!("{file}:{}", f.line),
    }
}

fn message_text(f: &RuleFinding) -> &str {
    without_location_prefix(&f.file, f.line, &f.message).text
}

fn print_integration_human(findings: &[IntegrationFinding]) -> std::io::Result<()> {
    for f in findings {
        diagnostic_line!(
            "integration[{}:{}] {}:{} {}",
            f.framework,
            f.suite,
            f.file,
            f.line,
            f.message
        );
    }
    Ok(())
}

fn print_blocking_rules<'a>(
    findings: &'a [RuleFinding],
    gaps: &mut parse_gaps::Groups<'a>,
    queries: &queries::Groups<'a>,
) -> std::io::Result<()> {
    queries.print(true)?;
    for finding in findings {
        if !queries.contains(finding) && !gaps.render(finding)? {
            print_rule(finding, false)?;
        }
    }
    Ok(())
}

fn print_advisories_human<'a>(
    findings: &'a [RuleFinding],
    gaps: &mut parse_gaps::Groups<'a>,
    queries: &queries::Groups<'a>,
    postgres_lock_inventory_configured_once: bool,
) -> std::io::Result<()> {
    for entries in group_by(findings, |f| (f.rule.as_str(), advisory::reason(f))) {
        let mut group = Vec::new();
        for finding in entries {
            if !queries.contains(finding) && !gaps.render(finding)? {
                group.push(finding);
            }
        }
        if group.is_empty() {
            continue;
        }
        if let [finding] = group.as_slice() {
            print_rule(finding, true)?;
        } else {
            print_advisory_group(&group, postgres_lock_inventory_configured_once)?;
        }
    }
    Ok(())
}

fn print_advisory_group(
    group: &[&RuleFinding],
    postgres_lock_inventory_configured_once: bool,
) -> std::io::Result<()> {
    let first = group[0];
    diagnostic_line!(
        "advisory {} ({} occurrences): {}",
        SafeText(&first.rule),
        group.len(),
        SafeText(advisory::reason(first))
    );
    let inventory =
        first.rule.starts_with("postgres-lock-") && postgres_lock_inventory_configured_once;
    let locations = locations_preview_with_inventory(group, advisory::location, inventory);
    diagnostic_line!("  locations: {locations}");
    Ok(())
}
