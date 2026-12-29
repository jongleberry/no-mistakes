//! `--format github`: one GitHub Actions workflow command per finding.
//! See plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md#github-annotations.

use crate::check_runner::CheckResults;
use no_mistakes::codebase::rules::test_no_duplicate_bodies::RULE_ID;
use std::io::Write as _;
use std::path::Path;

fn rule_location<'a>(rule: &str, file: &'a str, line: Option<usize>) -> (&'a str, Option<usize>) {
    if rule == RULE_ID && Path::new(file).is_absolute() {
        ("", None)
    } else {
        (file, line)
    }
}

fn data(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn property(value: &str) -> String {
    data(value).replace(':', "%3A").replace(',', "%2C")
}

fn annotation(level: &str, file: &str, line: Option<usize>, title: &str, message: &str) -> String {
    let line = line.map_or(String::new(), |line| format!(",line={line}"));
    let file = if file.is_empty() {
        String::new()
    } else {
        format!("file={}", property(file))
    };
    let separator = if file.is_empty() && line.is_empty() {
        ""
    } else {
        ","
    };
    format!(
        "::{level} {file}{line}{separator}title={}::{}",
        property(title),
        data(message)
    )
}

pub(in crate::check) fn print(results: &CheckResults) -> std::io::Result<()> {
    for line in lines(results) {
        writeln!(std::io::stdout(), "{line}")?;
    }
    Ok(())
}

pub(in crate::check) fn lines(results: &CheckResults) -> Vec<String> {
    let mut out = Vec::new();
    if results.partial {
        let mut scope = String::from("Partial check of named files only.");
        for entry in &results.skipped_rules {
            let label = super::text::skipped_rule_label(entry);
            scope.push_str(&format!(" Skipped {label} ({}).", entry.selector));
        }
        out.push(annotation("notice", "", None, "no-mistakes check", &scope));
    }
    for failure in &results.incomplete {
        let file = failure.file.as_deref().map_or(
            String::new(),
            no_mistakes_invocation::RepoPath::slash_os_display,
        );
        let (file, line) = rule_location(&failure.consumer, &file, None);
        out.push(annotation(
            if failure.is_blocking() {
                "error"
            } else {
                "warning"
            },
            file,
            line,
            &failure.consumer,
            &failure.message,
        ));
    }
    let failing =
        results.warnings.len() - results.analysis_warning_count.min(results.warnings.len());
    for warning in &results.warnings[..failing] {
        out.push(annotation("error", "", None, "warning", warning));
    }
    for v in &results.react {
        let message = v.detail.as_deref().unwrap_or(&v.rule);
        let message = format!("{}: {message}", v.component);
        out.push(annotation("error", &v.file, None, &v.rule, &message));
    }
    for f in &results.queues {
        out.push(annotation(
            "error",
            &f.file,
            Some(f.line),
            &f.kind,
            &f.message,
        ));
    }
    for f in &results.rules {
        let (file, line) = rule_location(&f.rule, &f.file, Some(f.line));
        out.push(annotation("error", file, line, &f.rule, &f.message));
    }
    for f in &results.integration {
        let title = format!("integration:{}", f.framework);
        out.push(annotation(
            "error",
            &f.file,
            Some(f.line as usize),
            &title,
            &f.message,
        ));
    }
    for f in &results.codebase {
        out.push(annotation(
            "error",
            &f.file,
            Some(f.line as usize),
            &f.rule,
            &f.message,
        ));
    }
    let new_sites: Vec<(&str, Option<usize>, Option<&str>)> = results
        .baseline_ratchet
        .iter()
        .flat_map(|report| &report.new)
        .map(|site| {
            (
                site.diagnostic_file.as_deref().unwrap_or(&site.file),
                site.line,
                site.message.as_deref(),
            )
        })
        .collect();
    // A new baseline site repeating an advisory's file, line, and message is the same finding.
    for f in results
        .advisories
        .iter()
        .filter(|f| !new_sites.contains(&(f.file.as_str(), Some(f.line), Some(f.message.as_str()))))
    {
        let (file, line) = rule_location(&f.rule, &f.file, Some(f.line));
        out.push(annotation("warning", file, line, &f.rule, &f.message));
    }
    if let Some(report) = &results.baseline_ratchet {
        for site in &report.new {
            let message = site.message.as_deref().unwrap_or("new baseline site");
            let message = format!("New {}: {message}", site.kind);
            let (file, line) = match site.diagnostic_file.as_deref() {
                Some(diagnostic_file) => {
                    let rule = site.kind.strip_prefix("advisory:").unwrap_or(&site.kind);
                    rule_location(rule, diagnostic_file, site.line)
                }
                None => (&*site.file, site.line),
            };
            out.push(annotation("error", file, line, &site.kind, &message));
        }
        for movement in &report.complexity_moves {
            out.push(annotation(
                "error",
                &movement.sources[0],
                None,
                "complexity",
                &movement.diagnostic(),
            ));
        }
        for entry in report.stale_without_moves() {
            let message = format!(
                "Stale baseline entry ({}); prune with no-mistakes check --write-baseline",
                entry.count
            );
            let file = if entry
                .kind
                .strip_prefix("advisory:")
                .is_some_and(|rule| rule == RULE_ID || super::is_disable_audit(rule))
                && no_mistakes::codebase::rules::test_no_duplicate_bodies::is_external_project_key(
                    &entry.file,
                ) {
                ""
            } else {
                &entry.file
            };
            out.push(annotation("error", file, None, &entry.kind, &message));
        }
    }
    out
}
