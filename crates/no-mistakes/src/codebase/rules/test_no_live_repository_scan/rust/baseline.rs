use super::super::RULE_ID;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::{ensure, Context, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::path::Path;

const BASELINE_VERSION: u32 = 1;

pub(super) struct Baseline {
    display: String,
    entries: Vec<BaselineEntry>,
}

struct BaselineEntry {
    file: String,
    target: String,
    line: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaselineDoc<'a> {
    version: u32,
    #[serde(borrow)]
    entries: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBaselineRow {
    file: String,
    target: String,
}

pub(super) fn read(root: &Path, sources: &SourceStore, path: Option<&str>) -> Result<Option<Baseline>> {
    let Some(path) = path else {
        return Ok(None);
    };
    let resolved = normalize_path(&crate::config::resolve(root, Path::new(path)));
    let display = relative_slash_path(root, &resolved);
    let source = sources
        .read_path(&resolved)
        .with_context(|| format!("read {RULE_ID} baseline `{display}`"))?;
    let doc: BaselineDoc<'_> = serde_json::from_str(&source)
        .with_context(|| format!("parse {RULE_ID} baseline `{display}`"))?;
    ensure!(
        doc.version == BASELINE_VERSION,
        "parse {RULE_ID} baseline `{display}`: unsupported version {} (expected {BASELINE_VERSION})",
        doc.version
    );
    let newlines: Vec<_> = source.match_indices('\n').map(|(offset, _)| offset).collect();
    let mut entries = Vec::with_capacity(doc.entries.len());
    for raw in doc.entries {
        let offset = (raw.get().as_ptr() as usize).saturating_sub(source.as_ptr() as usize);
        let line = newlines.partition_point(|&nl| nl < offset) + 1;
        let row: RawBaselineRow = serde_json::from_str(raw.get())
            .with_context(|| format!("parse {RULE_ID} baseline `{display}` row at line {line}"))?;
        ensure!(
            !row.file.trim().is_empty() && !row.target.trim().is_empty(),
            "parse {RULE_ID} baseline `{display}` row at line {line}: `file` and `target` must not be empty"
        );
        entries.push(BaselineEntry {
            file: row.file,
            target: row.target,
            line,
        });
    }
    Ok(Some(Baseline { display, entries }))
}

pub(super) fn apply(
    baseline: Option<&Baseline>,
    findings: Vec<RuleFinding>,
    uncertainty: &[RuleFinding],
) -> Vec<RuleFinding> {
    let Some(baseline) = baseline else {
        return findings;
    };
    let uncertain_files: std::collections::HashSet<&str> =
        uncertainty.iter().map(|f| f.file.as_str()).collect();
    let mut consumed = vec![false; baseline.entries.len()];
    let mut remaining = Vec::new();
    for finding in findings {
        let matched = finding.target.as_deref().and_then(|target| {
            baseline
                .entries
                .iter()
                .enumerate()
                .position(|(idx, entry)| {
                    !consumed[idx] && entry.file == finding.file && entry.target == target
                })
        });
        if let Some(idx) = matched {
            consumed[idx] = true;
        } else {
            remaining.push(finding);
        }
    }
    for (idx, entry) in baseline.entries.iter().enumerate() {
        if consumed[idx] || uncertain_files.contains(entry.file.as_str()) {
            continue;
        }
        remaining.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: baseline.display.clone(),
            line: entry.line,
            message: format!(
                "stale baseline entry for `{}` ({}) — remove it from `{}`",
                entry.file, entry.target, baseline.display
            ),
            import: None,
            target: Some(entry.file.clone()),
        });
    }
    remaining
}
