use super::{baseline_audit::AuditPaths, messages::RoutedFindings, RuleFinding};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::unused_allow_policies::UnusedAllowPolicies, DisableDirectivePolicy};
use crate::fx::{FxHashMap, FxHashSet};
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::rule_ids::UNUSED_ALLOW_ENTRY;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};

mod parse;
use parse::{read, Row};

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
        application: &mut RoutedFindings,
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
            findings.retain(|entry| {
                let Some(rows) = loaded.rows.get_mut(&entry.finding.file) else {
                    return true;
                };
                let matched = rows.iter().position(|row| row.matches(entry));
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
                    deleted || coverage & row.coverage(&file) != 0
                }).map(|row| {
                    let finding = RuleFinding {
                        rule: UNUSED_ALLOW_ENTRY.to_owned(),
                        message: format!(
                            "{}: unused test-correspondence baselineFile row `{}` matches no current finding; remove it so it cannot suppress a new finding",
                            loaded.display,
                            row.label(&file)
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

#[cfg(test)]
#[path = "baseline_tests.rs"]
mod tests;
