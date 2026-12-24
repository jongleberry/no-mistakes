//! The JSON baseline of a Markdown rule: one row for each accepted file.

use crate::pnpm_overrides_ban::keys::json_key_line;
use anyhow::{bail, Context, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_facts::path_norm::normalize_path;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) struct Baseline<'a, Row> {
    rule_id: &'static str,
    disabled: &'a dyn Fn(&str) -> bool,
    file: String,
    source: String,
    pub(crate) rows: BTreeMap<String, Row>,
}

impl<'a, Row: DeserializeOwned> Baseline<'a, Row> {
    pub(crate) fn read(
        rule_id: &'static str,
        root: &Path,
        path: Option<&Path>,
        tracked_files: &[PathBuf],
        disabled: &'a dyn Fn(&str) -> bool,
    ) -> Result<Self> {
        let Some(path) = path else {
            return Ok(Self {
                rule_id,
                disabled,
                file: String::new(),
                source: String::new(),
                rows: BTreeMap::new(),
            });
        };
        let baseline_path = normalize_path(&no_mistakes_rule_kernel::paths::resolve(root, path));
        if !tracked_files
            .iter()
            .any(|file| normalize_path(file) == baseline_path)
        {
            bail!(
                "{rule_id} options.baselineFile must reference a tracked repository file: {}",
                path.display()
            )
        }
        let source = std::fs::read_to_string(&baseline_path)
            .context(format!("read {rule_id} baseline {}", path.display()))?;
        Ok(Self {
            rule_id,
            disabled,
            file: crate::markdown_scope::finding_key(root, &baseline_path),
            rows: serde_json::from_str(&source)
                .with_context(|| format!("parse {rule_id} baseline JSON"))?,
            source,
        })
    }
}

impl<Row> Baseline<'_, Row> {
    /// The row is what has to change, so the finding is on the row. The row of a disabled file
    /// stays at that file, so its comment hides the finding: JSON takes no comment.
    pub(crate) fn stale(&self, key: &str, markdown_file: &str, problem: &str) -> RuleFinding {
        let (file, line) = if (self.disabled)(markdown_file) {
            (markdown_file.to_string(), 1)
        } else {
            (self.file.clone(), json_key_line(&self.source, key))
        };
        RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: self.rule_id.to_string(),
            file,
            line,
            message: format!("stale baseline entry for {markdown_file}: {problem}"),
            import: None,
            target: Some("stale-baseline".to_string()),
        }
    }
}
