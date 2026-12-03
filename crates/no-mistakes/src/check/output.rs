use crate::check_runner::{self, CheckResults};
use no_mistakes::cli::{print_json, Format};
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::unique_exports::UniqueExportFinding;
use no_mistakes::integration_tests::IntegrationFinding;
use no_mistakes::queue::CheckFinding;
use no_mistakes::react_traits;

mod text;
use text::{diagnostic_line, print_baseline, site_location};

pub(super) fn print(results: &CheckResults, format: Format) {
    match format {
        Format::Json => print_check_json(results),
        Format::Yml => print_check_yml(results),
        Format::Md => print_check_md(results),
        Format::Paths => print_check_paths(results),
        Format::Human => print_check_human(results),
    }
}

fn print_check_json(results: &CheckResults) {
    print_json(&check_runner::json_value(results));
}

fn print_check_yml(results: &CheckResults) {
    println!(
        "{}",
        no_mistakes::cli::yaml_string(&check_runner::json_value(results))
    );
}

fn print_check_md(results: &CheckResults) {
    diagnostic_line!("# no-mistakes check");
    diagnostic_line!("## react");
    for v in &results.react {
        diagnostic_line!("- `{}` `{}`: {}", v.file, v.component, v.rule);
    }
    diagnostic_line!("## queues");
    for f in &results.queues {
        diagnostic_line!("- `{}`:{} {}", f.file, f.line, f.message);
    }
    diagnostic_line!("## rules");
    for f in &results.rules {
        diagnostic_line!("- `{}`:{} {} {}", f.file, f.line, f.rule, f.message);
    }
    diagnostic_line!("## integration");
    for f in &results.integration {
        diagnostic_line!("- `{}`:{} {}", f.file, f.line, f.message);
    }
    diagnostic_line!("## codebase");
    for f in &results.codebase {
        diagnostic_line!(
            "- `{}`:{} `{}` {}",
            f.file,
            f.line,
            f.export_name,
            f.message
        );
    }
    diagnostic_line!("## advisories");
    for f in &results.advisories {
        diagnostic_line!("- `{}`:{} {} {}", f.file, f.line, f.rule, f.message);
    }
    if !results.skipped_rules.is_empty() {
        println!("## skippedRules");
        for entry in &results.skipped_rules {
            println!("- `{}` ({})", skipped_rule_label(entry), entry.selector);
        }
    }
    if let Some(report) = &results.baseline_ratchet {
        diagnostic_line!("## Baseline ratchet");
        print_baseline(report);
    }
}

macro_rules! path_line {
    ($($args:tt)*) => {
        println!("{}", text::usable_path(&format!($($args)*)))
    };
}

fn print_check_paths(results: &CheckResults) {
    for v in &results.react {
        path_line!("{}", v.file);
    }
    for f in &results.queues {
        path_line!("{}:{}", f.file, f.line);
    }
    for f in &results.rules {
        path_line!("{}:{}", f.file, f.line);
    }
    for f in &results.integration {
        path_line!("{}:{}", f.file, f.line);
    }
    for f in &results.codebase {
        path_line!("{}:{}:{}", f.file, f.line, f.export_name);
    }
    if let Some(report) = &results.baseline_ratchet {
        for site in &report.new {
            path_line!("{}", site_location(site));
        }
        for entry in &report.stale {
            path_line!("{}", entry.file);
        }
    }
}

fn print_check_human(results: &CheckResults) {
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
        path_line!(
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
        path_line!("{} {}:{} {}", f.rule, f.file, f.line, f.message);
    }
}

fn print_integration_human(findings: &[IntegrationFinding]) {
    for f in findings {
        path_line!(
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
        path_line!(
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
        path_line!("advisory {} {}:{} {}", f.rule, f.file, f.line, f.message);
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

pub(super) fn print_incomplete(results: &CheckResults) {
    for failure in &results.incomplete {
        let file = failure
            .file
            .as_ref()
            .map(|file| format!(" {}", file.display()))
            .unwrap_or_default();
        let property = failure
            .property
            .as_ref()
            .map(|property| format!(" [{property}]"))
            .unwrap_or_default();
        no_mistakes::diagnostics::print_stderr(format_args!(
            "incomplete {}{file}{property}: {}",
            failure.consumer, failure.message
        ));
    }
}
