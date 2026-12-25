use super::super::baseline_audit::{
    EXISTING_SOURCE, MANIFEST, SOURCE_LOCATION, SUBJECT, TEST_LOCATION,
};
use super::super::messages::{self, ClassifiedFinding, FindingKind};
use anyhow::{ensure, Context, Result};
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::path::Path;

const BASELINE_VERSION: u32 = 1;

enum RowMatch {
    Kind(FindingKind),
    LegacyMessage(String),
}

pub(super) struct Row {
    matcher: RowMatch,
    target: Option<String>,
    pub(super) line: usize,
}

impl Row {
    pub(super) fn matches(&self, entry: &ClassifiedFinding) -> bool {
        if self.target != entry.finding.target {
            return false;
        }
        match &self.matcher {
            RowMatch::Kind(kind) => *kind == entry.kind,
            RowMatch::LegacyMessage(message) => entry
                .finding
                .message
                .strip_prefix(message.as_str())
                .is_some_and(|rest| {
                    rest.is_empty()
                        || (entry.kind == FindingKind::SourceLocation
                            && rest.starts_with(messages::SOURCE_LOCATION_FIX))
                }),
        }
    }

    pub(super) fn label(&self, file: &str) -> String {
        match &self.matcher {
            RowMatch::Kind(kind) => match self.target.as_deref() {
                Some(target) => format!("{file}: {} ({target})", kind.as_str()),
                None => format!("{file}: {}", kind.as_str()),
            },
            RowMatch::LegacyMessage(message) => message.clone(),
        }
    }

    pub(super) fn coverage(&self, file: &str) -> u8 {
        match &self.matcher {
            RowMatch::Kind(kind) => kind.coverage_bit(),
            RowMatch::LegacyMessage(message) => {
                legacy_coverage(file, message, self.target.as_deref())
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionedDocument<'a> {
    version: u32,
    #[serde(borrow)]
    entries: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionedEntry {
    file: String,
    check: FindingKind,
    #[serde(default)]
    target: Option<String>,
}

pub(super) fn read<S: RuleSources>(
    sources: &S,
    path: &Path,
) -> Result<FxHashMap<String, Vec<Row>>> {
    let source = sources
        .read_path(path)
        .with_context(|| format!("read test correspondence baseline {}", path.display()))?;
    let newlines: Vec<_> = source
        .match_indices('\n')
        .map(|(offset, _)| offset)
        .collect();
    if source.trim_start().starts_with('{') {
        read_versioned(&source, &newlines, path)
    } else {
        read_legacy(&source, &newlines, path)
    }
}

fn read_versioned(
    source: &str,
    newlines: &[usize],
    path: &Path,
) -> Result<FxHashMap<String, Vec<Row>>> {
    let doc: VersionedDocument<'_> = serde_json::from_str(source)
        .with_context(|| format!("parse test correspondence baseline {}", path.display()))?;
    ensure!(
        doc.version == BASELINE_VERSION,
        "parse test correspondence baseline {}: unsupported baseline version {} (expected {BASELINE_VERSION})",
        path.display(),
        doc.version
    );
    let mut rows = fx_map();
    for raw in doc.entries {
        let line = row_line(source, newlines, raw);
        ensure!(
            raw.get().trim_start().starts_with('{'),
            "parse test correspondence baseline {} (row starts at line {line}): expected an object entry",
            path.display()
        );
        let entry: VersionedEntry = serde_json::from_str(raw.get()).with_context(|| {
            format!(
                "parse test correspondence baseline {} (row starts at line {line})",
                path.display()
            )
        })?;
        ensure!(
            !entry.file.is_empty(),
            "parse test correspondence baseline {} (row starts at line {line}): file must not be empty",
            path.display()
        );
        rows.entry(entry.file).or_insert_with(Vec::new).push(Row {
            matcher: RowMatch::Kind(entry.check),
            target: entry.target,
            line,
        });
    }
    Ok(rows)
}

fn read_legacy(
    source: &str,
    newlines: &[usize],
    path: &Path,
) -> Result<FxHashMap<String, Vec<Row>>> {
    let recorded: Vec<&RawValue> = serde_json::from_str(source)
        .with_context(|| format!("parse test correspondence baseline {}", path.display()))?;
    let mut rows = fx_map();
    for raw in recorded {
        let line = row_line(source, newlines, raw);
        let (file, message, target): (String, String, Option<String>) =
            serde_json::from_str(raw.get()).with_context(|| {
                format!(
                    "parse test correspondence baseline {} (row starts at line {line})",
                    path.display()
                )
            })?;
        rows.entry(file).or_insert_with(Vec::new).push(Row {
            matcher: RowMatch::LegacyMessage(message),
            target,
            line,
        });
    }
    Ok(rows)
}

fn row_line(source: &str, newlines: &[usize], raw: &RawValue) -> usize {
    // Borrowed RawValue rows retain their original offset in the input buffer.
    let offset = raw.get().as_ptr().addr() - source.as_ptr().addr();
    newlines.partition_point(|&newline| newline < offset) + 1
}

fn legacy_coverage(file: &str, message: &str, target: Option<&str>) -> u8 {
    let Some(message) = message
        .strip_prefix(file)
        .and_then(|message| message.strip_prefix(": "))
    else {
        return EXISTING_SOURCE;
    };
    match message {
        messages::INLINE_SUBJECT | messages::TEST_SUBJECT => SUBJECT,
        message
            if message.starts_with(messages::FOREIGN_SUBJECT)
                || message.starts_with(messages::SUBJECT_PARSE_FAILURE) =>
        {
            SUBJECT
        }
        messages::TEST_LOCATION => TEST_LOCATION,
        messages::SOURCE_LOCATION => SOURCE_LOCATION,
        messages::MANIFEST_PARSE_FAILURE if target == Some("unanalyzable") => MANIFEST,
        _ => EXISTING_SOURCE,
    }
}
