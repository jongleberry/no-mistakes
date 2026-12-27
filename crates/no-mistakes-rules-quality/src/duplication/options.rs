use super::RULE_ID;
use anyhow::{ensure, Result};
use no_mistakes_metrics::duplication::MIN_GAP_SIMILARITY;
use no_mistakes_rule_kernel::baseline::{relative_baseline_path, validate_entry, BaselineEntry};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct DuplicationThreshold {
    pub min_lines: u32,
    pub min_similarity: f32,
}

impl Default for DuplicationThreshold {
    fn default() -> Self {
        Self {
            min_lines: 5,
            min_similarity: 0.85,
        }
    }
}

impl DuplicationThreshold {
    fn validate(self) -> Result<Self> {
        ensure!(self.min_lines > 0, "duplication minLines must be positive");
        ensure!(
            (MIN_GAP_SIMILARITY..=1.0).contains(&self.min_similarity),
            "duplication minSimilarity must be between {MIN_GAP_SIMILARITY} and 1, inclusive"
        );
        Ok(self)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderThreshold {
    pub paths: Vec<String>,
    #[serde(default)]
    pub min_lines: Option<u32>,
    #[serde(default)]
    pub min_similarity: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct DuplicationRuleOptions {
    pub min_lines: u32,
    pub min_similarity: f32,
    pub min_tokens: usize,
    pub max_gap_lines: usize,
    pub include_generated: bool,
    pub thresholds: Vec<FolderThreshold>,
    pub baseline_file: Option<String>,
    pub exceptions: Vec<BaselineEntry>,
}

impl Default for DuplicationRuleOptions {
    fn default() -> Self {
        let defaults = DuplicationThreshold::default();
        Self {
            min_lines: defaults.min_lines,
            min_similarity: defaults.min_similarity,
            min_tokens: 25,
            max_gap_lines: 2,
            include_generated: false,
            thresholds: Vec::new(),
            baseline_file: None,
            exceptions: Vec::new(),
        }
    }
}

pub struct CompiledDuplicationOptions {
    default: DuplicationThreshold,
    folders: Vec<(GlobMatcher, DuplicationThreshold)>,
    pub min_tokens: usize,
    pub max_gap_lines: usize,
    pub include_generated: bool,
    pub baseline_file: Option<String>,
    pub exceptions: Vec<BaselineEntry>,
}

impl CompiledDuplicationOptions {
    pub fn compile(options: DuplicationRuleOptions) -> Result<Self> {
        ensure!(
            options.min_tokens > 0,
            "duplication minTokens must be positive"
        );
        let default = DuplicationThreshold {
            min_lines: options.min_lines,
            min_similarity: options.min_similarity,
        }
        .validate()?;
        let mut folders = Vec::with_capacity(options.thresholds.len());
        for folder in options.thresholds {
            ensure!(
                !folder.paths.is_empty(),
                "duplication threshold paths must not be empty"
            );
            let threshold = DuplicationThreshold {
                min_lines: folder.min_lines.unwrap_or(default.min_lines),
                min_similarity: folder.min_similarity.unwrap_or(default.min_similarity),
            }
            .validate()?;
            folders.push((
                GlobMatcher::new(&folder.paths, "duplication threshold paths")?,
                threshold,
            ));
        }
        if let Some(file) = &options.baseline_file {
            relative_baseline_path(RULE_ID, "options.baselineFile", file)?;
        }
        let mut seen = BTreeSet::new();
        for entry in &options.exceptions {
            validate_entry(RULE_ID, entry)?;
            ensure!(
                seen.insert((&entry.file, &entry.symbol)),
                "duplicate duplication baseline exception for {}:{}",
                entry.file,
                entry.symbol
            );
        }
        Ok(Self {
            default,
            folders,
            min_tokens: options.min_tokens,
            max_gap_lines: options.max_gap_lines,
            include_generated: options.include_generated,
            baseline_file: options.baseline_file,
            exceptions: options.exceptions,
        })
    }

    pub fn threshold_for(&self, file: &str) -> DuplicationThreshold {
        self.folders
            .iter()
            .find(|(matcher, _)| matcher.is_match(file))
            .map_or(self.default, |(_, threshold)| *threshold)
    }
}
