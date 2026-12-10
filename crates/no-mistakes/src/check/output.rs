use crate::check_runner::CheckResults;
use no_mistakes::cli::Format;

mod human;
mod markdown;
mod structured;

use no_mistakes::codebase::rules::{
    test_no_duplicate_bodies, RuleFinding, GITHUB_ACTIONS_RUNNER_POLICY,
};

fn has_literal_finding_fields(finding: &RuleFinding) -> bool {
    has_literal_rule_fields(&finding.rule) || is_disable_audit(&finding.rule)
}

fn is_disable_audit(rule: &str) -> bool {
    matches!(
        rule,
        "invalid-disable-directive" | "unused-disable-directive"
    )
}

fn has_literal_rule_fields(rule: &str) -> bool {
    matches!(
        rule,
        GITHUB_ACTIONS_RUNNER_POLICY | test_no_duplicate_bodies::RULE_ID
    )
}

fn has_literal_baseline_fields(kind: &str) -> bool {
    kind.strip_prefix("advisory:")
        .is_some_and(|rule| has_literal_rule_fields(rule) || is_disable_audit(rule))
}

struct RulePath<'a>(&'a RuleFinding);

impl std::fmt::Display for RulePath<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if has_literal_finding_fields(self.0) {
            write!(formatter, "{}:{}", SafeText(&self.0.file), self.0.line)
        } else {
            write!(formatter, "{}:{}", self.0.file, self.0.line)
        }
    }
}

pub(super) struct SafeText<'a>(pub(super) &'a str);

struct BaselineField<'a>(&'a str, &'a str);

impl std::fmt::Display for BaselineField<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if has_literal_baseline_fields(self.0) {
            SafeText(self.1).fmt(formatter)
        } else {
            formatter.write_str(self.1)
        }
    }
}

impl std::fmt::Display for SafeText<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, character) in self.0.char_indices() {
            if self.0[index..].starts_with("::") {
                formatter.write_str("\\u{3a}")?;
            } else if self.0[index..].starts_with("##[") {
                formatter.write_str("\\u{23}")?;
            } else if no_mistakes::text::should_escape(character) {
                write!(formatter, "{}", character.escape_default())?;
            } else {
                write!(formatter, "{character}")?;
            }
        }
        Ok(())
    }
}

pub(super) mod github;
mod text;
use text::{diagnostic_line, site_location, skipped_rule_label};

pub(super) fn print(results: &CheckResults, format: Format) {
    match format {
        Format::Json => structured::print_check_json(results),
        Format::Yml => structured::print_check_yml(results),
        Format::Md => print_check_md(results),
        Format::Paths => print_check_paths(results),
        Format::Human => human::print_check_human(results),
    }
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
        markdown::print_rule(f);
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
        markdown::print_rule(f);
    }
    if !results.skipped_rules.is_empty() {
        println!("## skippedRules");
        for entry in &results.skipped_rules {
            println!("- `{}` ({})", skipped_rule_label(entry), entry.selector);
        }
    }
    if let Some(report) = &results.baseline_ratchet {
        diagnostic_line!("## Baseline ratchet");
        markdown::print_baseline(report);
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
        path_line!("{}", RulePath(f));
    }
    for f in &results.integration {
        path_line!("{}:{}", f.file, f.line);
    }
    for f in &results.codebase {
        path_line!("{}:{}:{}", f.file, f.line, f.export_name);
    }
    if let Some(report) = &results.baseline_ratchet {
        for site in &report.new {
            path_line!("{}", BaselineField(&site.kind, &site_location(site)));
        }
        for entry in &report.stale {
            path_line!("{}", BaselineField(&entry.kind, &entry.file));
        }
    }
}

pub(super) fn print_incomplete(results: &CheckResults) {
    for failure in &results.incomplete {
        no_mistakes::diagnostics::print_stderr(format_args!("{}", incomplete_diagnostic(failure)));
    }
}

fn incomplete_diagnostic(failure: &no_mistakes::codebase::check_outcome::CheckFailure) -> String {
    let file = failure
        .file
        .as_ref()
        .map(|file| format!(" {}", SafeText(&file.to_string_lossy())))
        .unwrap_or_default();
    let property = failure
        .property
        .as_ref()
        .map(|property| format!(" [{}]", SafeText(property)))
        .unwrap_or_default();
    format!(
        "incomplete {}{file}{property}: {}",
        SafeText(&failure.consumer),
        SafeText(&failure.message)
    )
}

pub(super) fn print_warnings(warnings: &[String]) {
    for warning in warnings {
        no_mistakes::diagnostics::print_stderr(format_args!("{}", SafeText(warning)));
    }
}

fn print_stderr(args: std::fmt::Arguments<'_>) {
    // A wrapper can forward stderr to a CI log after this process exits.
    let line = args.to_string();
    no_mistakes::diagnostics::print_stderr(format_args!("{}", SafeText(&line)));
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
