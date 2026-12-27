//! Convert native coverage input at the boundary so the existing LCOV merger
//! owns path normalization, shard accounting and span lookups.
use no_mistakes_coverage::{to_lcov_minimal, CoverageReport};
use serde::Deserialize;
use std::collections::BTreeMap;

pub fn as_lcov(text: &str, resolve_go: impl FnMut(&str) -> Option<String>) -> Option<Vec<u8>> {
    let report = if text.starts_with("mode: ") {
        go(text, resolve_go)?
    } else if text.trim_start().starts_with('{') {
        python(text)?
    } else {
        return Some(text.as_bytes().to_vec());
    };
    Some(to_lcov_minimal(&report).into_bytes())
}

#[derive(Deserialize)]
struct PythonReport {
    files: BTreeMap<String, PythonLines>,
}

#[derive(Deserialize)]
struct PythonLines {
    executed_lines: Vec<u32>,
    missing_lines: Vec<u32>,
}

fn valid_path(file: &str) -> bool {
    !file.is_empty() && !file.contains(['\r', '\n', '\0']) && file.trim() == file
}

fn python(text: &str) -> Option<CoverageReport> {
    let data: PythonReport = serde_json::from_str(text).ok()?;
    let mut report = CoverageReport::new();
    for (file, lines) in data.files {
        if !valid_path(&file) {
            return None;
        }
        let entry = report.files.entry(file).or_default();
        // coverage.py can emit line zero for module entry, which has no source line.
        for line in lines.missing_lines {
            if line == 0 {
                continue;
            }
            entry.lines.insert(line, 0);
        }
        for line in lines.executed_lines {
            if line == 0 {
                continue;
            }
            if entry.lines.insert(line, 1) == Some(0) {
                return None;
            }
        }
    }
    Some(report)
}

fn position(raw: &str) -> Option<(u32, u32)> {
    let (row, column) = raw.split_once('.')?;
    let result = (row.parse().ok()?, column.parse().ok()?);
    (result.0 > 0 && result.1 > 0).then_some(result)
}

// Go's coverprofile is a line protocol. Split the two numeric fields from
// the right to retain spaces and drive letters in the source path.
fn go(text: &str, mut resolve_go: impl FnMut(&str) -> Option<String>) -> Option<CoverageReport> {
    let mut lines = text.lines();
    if !matches!(lines.next()?, "mode: set" | "mode: count" | "mode: atomic") {
        return None;
    }
    let mut report = CoverageReport::new();
    for row in lines {
        let (span, hits) = row.rsplit_once(' ')?;
        let hits = hits.parse::<u64>().ok()?;
        let (span, count) = span.rsplit_once(' ')?;
        let count = count.parse::<u32>().ok()?;
        let (file, span) = span.rsplit_once(':')?;
        let (start, end) = span.split_once(',')?;
        let start = position(start)?;
        if position(end)? < start || !valid_path(file) {
            return None;
        }
        if count == 0 {
            continue;
        }
        let Some(file) = resolve_go(file) else {
            continue;
        };
        // A basic block supplies one counter, not evidence about every
        // physical line between its start and the next control transfer.
        let entry = report.files.entry(file).or_default();
        let total = entry.lines.entry(start.0).or_default();
        *total = (*total).max(hits);
    }
    Some(report)
}
