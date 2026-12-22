use super::text::{diagnostic_line, print_baseline, print_skipped_rules_human};
use super::SafeText;
use crate::check_runner::{self, CheckResults};
use crate::human_findings::{
    group_by, locations_preview_with_inventory, outcome_summary, without_location_prefix,
};
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::unique_exports::UniqueExportFinding;
use no_mistakes::integration_tests::IntegrationFinding;
use no_mistakes::queue::CheckFinding;
use no_mistakes::react_traits;

pub(super) fn print_check_human(results: &CheckResults) {
    let blocking = blocking_count(results);
    let advisories = results.advisories.len();
    let failed = blocking > 0
        || results.has_blocking_incomplete()
        || results.warnings.len() > results.analysis_warning_count;
    let baseline_has_output = results.baseline_ratchet.as_ref().is_some_and(|report| {
        report.baseline_updated
            || !report.growth.is_empty()
            || !report.new.is_empty()
            || !report.stale.is_empty()
    });

    if blocking > 0 {
        diagnostic_line!("blocking findings ({blocking}):");
    }
    if !results.react.is_empty() {
        react_traits::print_violations(&results.react);
    }
    print_queue_human(&results.queues);
    print_rules_human(&results.rules);
    print_integration_human(&results.integration);
    print_codebase_human(&results.codebase);
    if let Some(report) = &results.baseline_ratchet {
        print_baseline(report);
    }
    if advisories > 0 {
        diagnostic_line!("advisories ({advisories}):");
    }
    print_advisories_human(
        &results.advisories,
        results.postgres_lock_inventory_configured_once,
    );
    print_skipped_rules_human(&results.skipped_rules);
    print_skill_pointers(results);
    if failed || advisories > 0 || baseline_has_output || !results.skipped_rules.is_empty() {
        diagnostic_line!("{}", outcome_summary("check", failed, blocking, advisories));
    }
}

fn print_skill_pointers(results: &CheckResults) {
    for skill in check_runner::skills(results) {
        let name = &skill.name;
        diagnostic_line!(
            "Rules skill for these findings: {name} — load it if you have it; otherwise run: no-mistakes skill {name}"
        );
    }
}

fn blocking_count(results: &CheckResults) -> usize {
    let baseline_failures = results
        .baseline_ratchet
        .as_ref()
        .map(|report| report.new.len() + report.stale.len())
        .unwrap_or_default();
    results.react.len()
        + results.queues.len()
        + results.rules.len()
        + results.integration.len()
        + results.codebase.len()
        + baseline_failures
}

fn print_queue_human(findings: &[CheckFinding]) {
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
}

fn print_rules_human(findings: &[RuleFinding]) {
    for f in findings {
        print_rule(f, false);
    }
}

fn print_rule(f: &RuleFinding, advisory: bool) {
    if !advisory {
        diagnostic_line!(
            "{} {}:{} {}",
            SafeText(&f.rule),
            SafeText(&f.file),
            f.line,
            SafeText(&f.message)
        );
        return;
    }
    let message = without_location_prefix(&f.file, f.line, &f.message);
    if let Some(column) = message.column {
        diagnostic_line!(
            "advisory {} {}:{}:{} {}",
            SafeText(&f.rule),
            SafeText(&f.file),
            f.line,
            column,
            SafeText(message.text)
        );
    } else {
        diagnostic_line!(
            "advisory {} {}:{} {}",
            SafeText(&f.rule),
            SafeText(&f.file),
            f.line,
            SafeText(message.text)
        );
    }
}

fn advisory_message(f: &RuleFinding) -> &str {
    without_location_prefix(&f.file, f.line, &f.message).text
}

fn print_integration_human(findings: &[IntegrationFinding]) {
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
}

fn print_codebase_human(findings: &[UniqueExportFinding]) {
    for f in findings {
        diagnostic_line!(
            "{}[{}] {}:{} {}",
            f.rule,
            f.export_name,
            f.file,
            f.line,
            f.message
        );
    }
}

fn print_advisories_human(findings: &[RuleFinding], postgres_lock_inventory_configured_once: bool) {
    for group in group_by(findings, |f| (f.rule.as_str(), advisory_message(f))) {
        if let [finding] = group.as_slice() {
            print_rule(finding, true);
        } else {
            print_advisory_group(&group, postgres_lock_inventory_configured_once);
        }
    }
}

fn print_advisory_group(group: &[&RuleFinding], postgres_lock_inventory_configured_once: bool) {
    let first = group[0];
    diagnostic_line!(
        "advisory {} ({} occurrences): {}",
        SafeText(&first.rule),
        group.len(),
        SafeText(advisory_message(first))
    );
    let location = |finding: &RuleFinding| {
        let message = without_location_prefix(&finding.file, finding.line, &finding.message);
        match message.column {
            Some(column) => format!("{}:{}:{}", SafeText(&finding.file), finding.line, column),
            None => format!("{}:{}", SafeText(&finding.file), finding.line),
        }
    };
    let include_lock_inventory =
        first.rule.starts_with("postgres-lock-") && postgres_lock_inventory_configured_once;
    let locations = locations_preview_with_inventory(group, location, include_lock_inventory);
    diagnostic_line!("  locations: {locations}");
}
