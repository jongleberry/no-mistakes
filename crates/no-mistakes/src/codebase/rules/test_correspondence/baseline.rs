use super::{baseline_audit::AuditPaths, AnalysisDiagnostics, RuleFinding};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::unused_allow_policies::UnusedAllowPolicies, DisableDirectivePolicy};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::rule_ids::UNUSED_ALLOW_ENTRY;
use serde_json::value::RawValue;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};

struct Row {
    message: String,
    target: Option<String>,
    line: usize,
}

struct Loaded {
    root: PathBuf,
    display: String,
    policy: DisableDirectivePolicy,
    rows: FxHashMap<String, Vec<Row>>,
    universe: FxHashSet<String>,
    uncertain: FxHashSet<String>,
    coverage: FxHashMap<String, u8>,
}

#[derive(Default)]
pub(crate) struct Baselines {
    files: FxHashMap<PathBuf, Loaded>,
    failed: bool,
}

impl Baselines {
    pub(super) fn apply(
        &mut self,
        root: &Path,
        sources: Option<&SourceStore>,
        (path, policy): (&str, DisableDirectivePolicy),
        audit: AuditPaths,
        universe: &[PathBuf],
        application: &mut AnalysisDiagnostics,
    ) -> Result<()> {
        let path = normalize_path(&crate::config::resolve(root, Path::new(path)));
        let loaded = match self.files.entry(path) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let sources = sources
                    .context("test correspondence baseline requires the prepared source store")?;
                let rows = read(sources, entry.key())?;
                let display = relative_slash_path(root, entry.key());
                entry.insert(Loaded {
                    root: root.to_path_buf(),
                    display,
                    policy: DisableDirectivePolicy::Ignore,
                    rows,
                    universe: FxHashSet::default(),
                    uncertain: FxHashSet::default(),
                    coverage: FxHashMap::default(),
                })
            }
        };
        loaded.policy = loaded.policy.stricter(policy);
        loaded
            .universe
            .extend(universe.iter().map(|file| relative_slash_path(root, file)));
        loaded.uncertain.extend(audit.uncertain);
        for (file, coverage) in audit.coverage {
            *loaded.coverage.entry(file).or_default() |= coverage;
        }
        for findings in [&mut application.findings, &mut application.advisories] {
            findings.retain(|finding| {
                let Some(rows) = loaded.rows.get_mut(&finding.file) else {
                    return true;
                };
                let matched = rows
                    .iter()
                    .position(|row| row.message == finding.message && row.target == finding.target);
                if let Some(index) = matched {
                    rows.swap_remove(index);
                }
                matched.is_none()
            });
        }
        Ok(())
    }

    pub(crate) fn fail(&mut self) {
        self.failed = true;
    }

    pub(crate) fn unused(&mut self, policies: &UnusedAllowPolicies) -> Vec<RuleFinding> {
        let mut findings = Vec::new();
        if self.failed {
            return findings;
        }
        for loaded in self.files.values_mut() {
            if loaded.policy == DisableDirectivePolicy::Ignore {
                continue;
            }
            let universe = std::mem::take(&mut loaded.universe);
            for (file, rows) in std::mem::take(&mut loaded.rows) {
                let deleted = !universe.contains(&file)
                    && !loaded.root.join(&file).exists()
                    && !loaded.uncertain.contains(&file);
                let coverage = loaded.coverage.get(&file).copied().unwrap_or_default();
                findings.extend(rows.into_iter().filter(|row| {
                    deleted || coverage & row_coverage(&file, row) != 0
                }).map(|row| {
                    let finding = RuleFinding {
                        rule: UNUSED_ALLOW_ENTRY.to_owned(),
                        message: format!(
                            "{}: unused test-correspondence baselineFile row `{}` matches no current finding; remove it so it cannot suppress a new finding",
                            loaded.display, row.message
                        ),
                        file: loaded.display.clone(),
                        line: row.line,
                        import: Some(super::RULE_ID.to_owned()),
                        target: Some(file.clone()),
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    };
                    policies.record(&finding, loaded.policy);
                    finding
                }));
            }
        }
        findings.sort_by(|left, right| {
            (&left.file, left.line, &left.target).cmp(&(&right.file, right.line, &right.target))
        });
        findings
    }
}

fn read(sources: &SourceStore, path: &Path) -> Result<FxHashMap<String, Vec<Row>>> {
    let source = sources
        .read_path(path)
        .with_context(|| format!("read test correspondence baseline {}", path.display()))?;
    let recorded: Vec<&RawValue> = serde_json::from_str(&source)
        .with_context(|| format!("parse test correspondence baseline {}", path.display()))?;
    let newlines: Vec<_> = source.match_indices('\n').map(|(offset, _)| offset).collect();
    let mut rows = fx_map();
    for raw in recorded {
        let row = raw.get();
        // Borrowed RawValue rows retain their original offset in the input buffer.
        let offset = row.as_ptr().addr() - source.as_ptr().addr();
        let line = newlines.partition_point(|&newline| newline < offset) + 1;
        let (file, message, target): (String, String, Option<String>) =
            serde_json::from_str(row).with_context(|| {
                format!(
                    "parse test correspondence baseline {} (row starts at line {line})",
                    path.display()
                )
            })?;
        rows.entry(file).or_insert_with(Vec::new).push(Row {
            message,
            target,
            line,
        });
    }
    Ok(rows)
}

fn row_coverage(file: &str, row: &Row) -> u8 {
    use super::baseline_audit::{
        EXISTING_SOURCE, MANIFEST, SOURCE_LOCATION, SUBJECT, TEST_LOCATION,
    };
    use super::messages;
    let Some(message) = row
        .message
        .strip_prefix(file)
        .and_then(|message| message.strip_prefix(": "))
    else {
        return EXISTING_SOURCE;
    };
    match message {
        messages::INLINE_SUBJECT | messages::TEST_SUBJECT => SUBJECT,
        message if message.starts_with(messages::FOREIGN_SUBJECT)
            || message.starts_with(messages::SUBJECT_PARSE_FAILURE) => SUBJECT,
        messages::TEST_LOCATION => TEST_LOCATION,
        messages::SOURCE_LOCATION => SOURCE_LOCATION,
        messages::MANIFEST_PARSE_FAILURE if row.target.as_deref() == Some("unanalyzable") => {
            MANIFEST
        }
        _ => EXISTING_SOURCE,
    }
}
