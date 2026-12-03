use crate::check_runner::{self, CheckResults};
use no_mistakes::cli::{print_json, Format};

mod human;
mod markdown;

use markdown::{MarkdownCode, MarkdownText};

struct SafeText<'a>(&'a str);

impl std::fmt::Display for SafeText<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, character) in self.0.char_indices() {
            if self.0[index..].starts_with("::") {
                formatter.write_str("\\u{3a}")?;
            } else if self.0[index..].starts_with("##[") {
                formatter.write_str("\\u{23}")?;
            } else if character.is_control() || matches!(character, '\u{2028}' | '\u{2029}') {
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
use text::{
    diagnostic_line, print_baseline, site_location, skipped_rule_label,
};

pub(super) fn print(results: &CheckResults, format: Format) {
    match format {
        Format::Json => print_check_json(results),
        Format::Yml => print_check_yml(results),
        Format::Md => print_check_md(results),
        Format::Paths => print_check_paths(results),
        Format::Human => human::print_check_human(results),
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
        diagnostic_line!(
            "- {}:{} {}",
            MarkdownCode(&f.file),
            f.line,
            MarkdownText(&f.message)
        );
    }
    diagnostic_line!("## rules");
    for f in &results.rules {
        diagnostic_line!(
            "- {}:{} {} {}",
            MarkdownCode(&f.file),
            f.line,
            MarkdownText(&f.rule),
            MarkdownText(&f.message)
        );
    }
    diagnostic_line!("## integration");
    for f in &results.integration {
        diagnostic_line!(
            "- {}:{} {}",
            MarkdownCode(&f.file),
            f.line,
            MarkdownText(&f.message)
        );
    }
    diagnostic_line!("## codebase");
    for f in &results.codebase {
        diagnostic_line!(
            "- {}:{} {} {}",
            MarkdownCode(&f.file),
            f.line,
            MarkdownCode(&f.export_name),
            MarkdownText(&f.message)
        );
    }
    diagnostic_line!("## advisories");
    for f in &results.advisories {
        diagnostic_line!(
            "- {}:{} {} {}",
            MarkdownCode(&f.file),
            f.line,
            MarkdownText(&f.rule),
            MarkdownText(&f.message)
        );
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
