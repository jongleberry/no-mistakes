use crate::human_findings::{
    group_by, locations_preview, outcome_summary, without_location_prefix, FullListPointer,
};
use anyhow::Result;
use no_mistakes::cli::{print_json, Format};
use no_mistakes::queue::{CheckFinding, CheckReport, Diagnostic};

macro_rules! output_line {
    ($($args:tt)*) => {
        print_line(format_args!($($args)*))
    };
}

fn print_line(args: std::fmt::Arguments<'_>) {
    let line = args.to_string();
    let mut escaped = String::with_capacity(line.len());
    no_mistakes::text::escape_workflow_log_line(&line, &mut escaped);
    println!("{escaped}");
}

pub(in crate::queues) fn print_check(
    findings: &[CheckFinding],
    diagnostics: &[Diagnostic],
    format: Format,
    include_diagnostics: bool,
) -> Result<()> {
    match format {
        Format::Json => {
            print_json_check(findings, diagnostics, include_diagnostics);
            Ok(())
        }
        Format::Yml => print_yml_check(findings, diagnostics, include_diagnostics),
        Format::Md => {
            print_markdown_check(findings, diagnostics, include_diagnostics);
            Ok(())
        }
        Format::Paths => {
            print_paths_check(findings);
            Ok(())
        }
        Format::Human => {
            print_check_human(findings);
            Ok(())
        }
    }
}

fn print_json_check(
    findings: &[CheckFinding],
    diagnostics: &[Diagnostic],
    include_diagnostics: bool,
) {
    if include_diagnostics {
        print_json(&CheckReport {
            findings,
            diagnostics,
        });
    } else {
        print_json(findings);
    }
}

fn print_yml_check(
    findings: &[CheckFinding],
    diagnostics: &[Diagnostic],
    include_diagnostics: bool,
) -> Result<()> {
    if include_diagnostics {
        println!(
            "{}",
            serde_yaml::to_string(&CheckReport {
                findings,
                diagnostics,
            })?
        );
    } else {
        println!("{}", serde_yaml::to_string(findings)?);
    }
    Ok(())
}

fn print_markdown_check(findings: &[CheckFinding], diagnostics: &[Diagnostic], include: bool) {
    println!("# Queue check");
    for finding in findings {
        println!("- `{}`:{} {}", finding.file, finding.line, finding.message);
    }
    if include && !diagnostics.is_empty() {
        println!("## diagnostics");
        for diagnostic in diagnostics {
            println!(
                "- `{}`:{} ({}) {}",
                diagnostic.file, diagnostic.line, diagnostic.severity, diagnostic.message
            );
        }
    }
}

fn print_paths_check(findings: &[CheckFinding]) {
    for finding in findings {
        println!("{}:{}", finding.file, finding.line);
    }
}

fn print_check_human(findings: &[CheckFinding]) {
    let groups = group_by(findings, |finding| {
        (
            finding.kind.as_str(),
            finding.job.as_deref(),
            queue_message(finding),
            finding.is_advisory(),
        )
    });
    let blocking = findings
        .iter()
        .filter(|finding| !finding.is_advisory())
        .count();
    let advisories = findings.len() - blocking;
    if blocking > 0 {
        output_line!("blocking findings ({blocking}):");
    }
    for finding in findings.iter().filter(|finding| !finding.is_advisory()) {
        print_queue_finding(finding, false);
    }
    if advisories > 0 {
        output_line!("advisories ({advisories}):");
    }
    for group in groups.iter().filter(|group| group[0].is_advisory()) {
        if let [finding] = group.as_slice() {
            print_queue_finding(finding, true);
        } else {
            print_queue_group(group);
        }
    }
    if !findings.is_empty() {
        output_line!(
            "{}",
            outcome_summary("queues check", blocking > 0, blocking, advisories)
        );
    }
}

fn queue_message(finding: &CheckFinding) -> &str {
    without_location_prefix(&finding.file, finding.line, &finding.message).text
}

fn print_queue_finding(finding: &CheckFinding, advisory: bool) {
    if !advisory {
        output_line!(
            "{}[{}] {}:{} {}",
            finding.kind,
            finding.job.as_deref().unwrap_or("*"),
            finding.file,
            finding.line,
            finding.message
        );
        return;
    }
    let message = without_location_prefix(&finding.file, finding.line, &finding.message);
    let location = match message.column {
        Some(column) => format!("{}:{}:{}", finding.file, finding.line, column),
        None => format!("{}:{}", finding.file, finding.line),
    };
    output_line!(
        "advisory {}[{}] {} {}",
        finding.kind,
        finding.job.as_deref().unwrap_or("*"),
        location,
        message.text
    );
}

fn print_queue_group(group: &[&CheckFinding]) {
    let first = group[0];
    output_line!(
        "advisory {}[{}] ({} occurrences): {}",
        first.kind,
        first.job.as_deref().unwrap_or("*"),
        group.len(),
        queue_message(first)
    );
    let location = |finding: &CheckFinding| {
        let message = without_location_prefix(&finding.file, finding.line, &finding.message);
        match message.column {
            Some(column) => format!("{}:{}:{}", finding.file, finding.line, column),
            None => format!("{}:{}", finding.file, finding.line),
        }
    };
    let locations = locations_preview(group, location, FullListPointer::QueuesCheckJson);
    output_line!("  locations: {locations}");
}
