use super::text::{diagnostic_line, print_baseline};
use super::SafeText;
use crate::check_runner::CheckResults;
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::unique_exports::UniqueExportFinding;
use no_mistakes::integration_tests::IntegrationFinding;
use no_mistakes::queue::CheckFinding;
use no_mistakes::react_traits;

pub(super) fn print_check_human(results: &CheckResults) {
    if !results.react.is_empty() {
        react_traits::print_violations(&results.react);
    }
    print_queue_human(&results.queues);
    print_rules_human(&results.rules);
    print_integration_human(&results.integration);
    print_codebase_human(&results.codebase);
    print_advisories_human(&results.advisories);
    print_skipped_rules_human(&results.skipped_rules);
    if let Some(report) = &results.baseline_ratchet {
        print_baseline(report);
    }
}

fn print_queue_human(findings: &[CheckFinding]) {
    for f in findings {
        diagnostic_line!(
            "{}[{}] {}:{} {}",
            SafeText(&f.kind),
            SafeText(f.job.as_deref().unwrap_or("*")),
            SafeText(&f.file),
            f.line,
            SafeText(&f.message)
        );
    }
}

fn print_rules_human(findings: &[RuleFinding]) {
    for f in findings {
        diagnostic_line!(
            "{} {}:{} {}",
            SafeText(&f.rule),
            SafeText(&f.file),
            f.line,
            SafeText(&f.message)
        );
    }
}

fn print_integration_human(findings: &[IntegrationFinding]) {
    for f in findings {
        diagnostic_line!(
            "integration[{}:{}] {}:{} {}",
            SafeText(&f.framework),
            SafeText(&f.suite),
            SafeText(&f.file),
            f.line,
            SafeText(&f.message)
        );
    }
}

fn print_codebase_human(findings: &[UniqueExportFinding]) {
    for f in findings {
        diagnostic_line!(
            "{}[{}] {}:{} {}",
            SafeText(&f.rule),
            SafeText(&f.export_name),
            SafeText(&f.file),
            f.line,
            SafeText(&f.message)
        );
    }
}

fn print_advisories_human(findings: &[RuleFinding]) {
    for f in findings {
        diagnostic_line!(
            "advisory {} {}:{} {}",
            SafeText(&f.rule),
            SafeText(&f.file),
            f.line,
            SafeText(&f.message)
        );
    }
}

fn print_skipped_rules_human(
    skipped: &[no_mistakes::codebase::rules::rule_selectors::SkippedRule],
) {
    if skipped.is_empty() {
        return;
    }
    let noun = if skipped.len() == 1 { "rule" } else { "rules" };
    let mut selectors = Vec::new();
    for entry in skipped {
        let kind = match entry.reason {
            no_mistakes::codebase::rules::rule_selectors::SkippedRuleReason::MatchedSkip => "skip",
            no_mistakes::codebase::rules::rule_selectors::SkippedRuleReason::ExcludedByOnly => {
                "only"
            }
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
    println!(
        "skipped {} {noun} ({}): {rules}",
        skipped.len(),
        selectors.join("; ")
    );
}

fn skipped_rule_label(entry: &no_mistakes::codebase::rules::rule_selectors::SkippedRule) -> String {
    match entry.application_index {
        Some(index) => format!("{}#{index}", entry.rule),
        None => entry.rule.clone(),
    }
}
