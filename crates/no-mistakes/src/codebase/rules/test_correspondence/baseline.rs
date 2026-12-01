use super::{baseline_audit::AuditPaths, AnalysisDiagnostics, RuleFinding};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::rule_ids::UNUSED_ALLOW_ENTRY;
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
    rows: FxHashMap<String, Vec<Row>>,
    universe: FxHashSet<String>,
    checked: FxHashSet<String>,
    uncertain: FxHashSet<String>,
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
        path: &str,
        audit: AuditPaths,
        universe: &[PathBuf],
        application: &mut AnalysisDiagnostics,
    ) -> Result<()> {
        let path = normalize_path(&root.join(path));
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
                    rows,
                    universe: FxHashSet::default(),
                    checked: FxHashSet::default(),
                    uncertain: FxHashSet::default(),
                })
            }
        };
        loaded
            .universe
            .extend(universe.iter().map(|file| relative_slash_path(root, file)));
        loaded.checked.extend(audit.checked);
        loaded.uncertain.extend(audit.uncertain);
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

    pub(crate) fn unused(&mut self) -> Vec<RuleFinding> {
        let mut findings = Vec::new();
        if self.failed {
            return findings;
        }
        for loaded in self.files.values_mut() {
            let (universe, checked) = (
                std::mem::take(&mut loaded.universe),
                std::mem::take(&mut loaded.checked),
            );
            for (file, rows) in std::mem::take(&mut loaded.rows) {
                if loaded.uncertain.contains(&file) || !checked.contains(&file)
                    && (universe.contains(&file) || loaded.root.join(&file).exists())
                {
                    continue;
                }
                findings.extend(rows.into_iter().map(|row| RuleFinding {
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
    let recorded: Vec<(String, String, Option<String>)> = serde_json::from_str(&source)
        .with_context(|| format!("parse test correspondence baseline {}", path.display()))?;
    let lines = row_lines(&source);
    let located = lines.len() == recorded.len();
    let mut rows = fx_map();
    for (index, (file, message, target)) in recorded.into_iter().enumerate() {
        let line = if located { lines[index] } else { 1 };
        rows.entry(file).or_insert_with(Vec::new).push(Row {
            message,
            target,
            line,
        });
    }
    Ok(rows)
}

fn row_lines(source: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .skip(1)
        .filter(|(_, line)| line.trim_start().starts_with('['))
        .map(|(index, _)| index + 1)
        .collect()
}
