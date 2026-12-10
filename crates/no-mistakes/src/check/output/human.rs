use super::text::{diagnostic_line, print_baseline, print_skipped_rules_human};
use super::SafeText;
use crate::check_runner::CheckResults;
use no_mistakes::codebase::rules::{RuleFinding, GITHUB_ACTIONS_RUNNER_POLICY};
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
    let prefix = if advisory { "advisory " } else { "" };
    if f.rule == GITHUB_ACTIONS_RUNNER_POLICY {
        diagnostic_line!(
            "{prefix}{} {}:{} {}",
            SafeText(&f.rule),
            SafeText(&f.file),
            f.line,
            SafeText(&f.message)
        );
    } else {
        diagnostic_line!(
            "{prefix}{} {}:{} {}",
            f.rule,
            SafeText(&f.file),
            f.line,
            f.message
        );
    }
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

fn print_advisories_human(findings: &[RuleFinding]) {
    for f in findings {
        print_rule(f, true);
    }
}
