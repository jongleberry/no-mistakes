//! `--format github`: one GitHub Actions workflow command per finding.
//! See docs/cli/check.md#github-annotations.

use crate::check_runner::CheckResults;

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

pub(in crate::check) fn print(results: &CheckResults) {
    for line in lines(results) {
        println!("{line}");
    }
}

pub(in crate::check) fn lines(results: &CheckResults) -> Vec<String> {
    let mut out = Vec::new();
    for failure in &results.incomplete {
        let file = failure.file.as_deref().map_or(
            String::new(),
            no_mistakes_invocation::RepoPath::slash_os_display,
        );
        out.push(annotation(
            "error",
            &file,
            None,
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
        out.push(annotation(
            "error",
            &f.file,
            Some(f.line),
            &f.rule,
            &f.message,
        ));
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
        .map(|site| (site.file.as_str(), site.line, site.message.as_deref()))
        .collect();
    // A new baseline site repeating an advisory's file, line, and message is the same finding.
    for f in results
        .advisories
        .iter()
        .filter(|f| !new_sites.contains(&(f.file.as_str(), Some(f.line), Some(f.message.as_str()))))
    {
        out.push(annotation(
            "warning",
            &f.file,
            Some(f.line),
            &f.rule,
            &f.message,
        ));
    }
    if let Some(report) = &results.baseline_ratchet {
        for site in &report.new {
            let message = site.message.as_deref().unwrap_or("new baseline site");
            let message = format!("New {}: {message}", site.kind);
            out.push(annotation(
                "error", &site.file, site.line, &site.kind, &message,
            ));
        }
        for entry in &report.stale {
            let message = format!(
                "Stale baseline entry ({}); prune with no-mistakes check --write-baseline",
                entry.count
            );
            out.push(annotation(
                "error",
                &entry.file,
                None,
                &entry.kind,
                &message,
            ));
        }
    }
    out
}
