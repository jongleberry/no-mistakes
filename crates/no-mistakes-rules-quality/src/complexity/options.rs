use anyhow::{ensure, Result};
use no_mistakes_rule_kernel::baseline::{
    relative_baseline_path, validate_entry, BaselineEntry, BaselineSource, IndexedBaselineEntry,
};
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const RULE_ID: &str = "complexity";
pub const DEFAULT_MAX_COMPLEXITY: u32 = 15;

// Only omission may disable a file limit. Option<u32> alone also accepts null.
fn file_limit<'de, D: serde::Deserializer<'de>>(value: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(value).map(Some)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderThreshold {
    pub paths: Vec<String>,
    pub max: Option<u32>,
    #[serde(
        default,
        deserialize_with = "file_limit",
        skip_serializing_if = "Option::is_none"
    )]
    pub file_max: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComplexityRuleOptions {
    #[serde(default)]
    pub max: Option<u32>,
    #[serde(
        default,
        deserialize_with = "file_limit",
        skip_serializing_if = "Option::is_none"
    )]
    pub file_max: Option<u32>,
    #[serde(default)]
    pub thresholds: Vec<FolderThreshold>,
    #[serde(default)]
    pub baseline_file: Option<String>,
    #[serde(default)]
    pub exceptions: Vec<BaselineEntry>,
    #[serde(default)]
    pub count_optional_chaining: bool,
}

pub(crate) struct StaleEntry {
    pub(crate) kind: &'static str,
    pub(crate) file: String,
    pub(crate) line: usize,
}

pub struct CompiledFolderThreshold {
    matcher: GlobMatcher,
    max: Option<u32>,
    file_max: Option<u32>,
}

pub struct CompiledComplexityOptions {
    pub max: u32,
    pub file_max: Option<u32>,
    pub thresholds: Vec<CompiledFolderThreshold>,
    pub baseline_file: Option<String>,
    pub exceptions: Vec<BaselineEntry>,
    pub count_optional_chaining: bool,
    pub config: ConfigEntries,
}

impl CompiledComplexityOptions {
    /// Where to remove a stale entry, and what to call it.
    pub(crate) fn stale_entry(
        &self,
        indexed: &IndexedBaselineEntry,
        baseline_file: Option<&str>,
    ) -> StaleEntry {
        let entry = &indexed.entry;
        let index = self.exceptions.iter().position(|exception| {
            (&exception.file, &exception.symbol) == (&entry.file, &entry.symbol)
        });
        let (kind, (file, line)) = match (indexed.source, index) {
            (BaselineSource::Inline, Some(index)) => (
                "exceptions",
                self.config.location("exceptions", index.into()),
            ),
            _ => {
                let file = baseline_file.unwrap_or(&entry.file);
                ("baseline", (file.to_string(), 1))
            }
        };
        StaleEntry { kind, file, line }
    }

    pub fn compile(options: ComplexityRuleOptions) -> Result<Self> {
        Self::compile_for(options, RULE_ID, DEFAULT_MAX_COMPLEXITY)
    }

    pub(crate) fn compile_for(
        options: ComplexityRuleOptions,
        rule_id: &str,
        default_max: u32,
    ) -> Result<Self> {
        let max = options.max.unwrap_or(default_max);
        ensure!(
            max >= 1,
            "Rule `{rule_id}` has invalid value {max} for `options.max`. Expected a positive integer."
        );
        ensure!(
            options.file_max != Some(0),
            "Rule `{rule_id}` requires a positive integer for `options.fileMax`."
        );
        let mut thresholds = Vec::with_capacity(options.thresholds.len());
        for (index, entry) in options.thresholds.into_iter().enumerate() {
            ensure!(
                !entry.paths.is_empty(),
                "Rule `{rule_id}` has empty `paths` in `options.thresholds[{index}]`. Expected at least one glob pattern."
            );
            ensure!(
                entry.paths.iter().all(|p| !p.trim().is_empty()),
                "Rule `{rule_id}` has blank glob pattern in `options.thresholds[{index}].paths`."
            );
            ensure!(
                entry.max.is_some() || entry.file_max.is_some(),
                "Rule `{rule_id}` requires {} in options.thresholds[{index}].",
                if rule_id == RULE_ID {
                    "max or fileMax"
                } else {
                    "max"
                }
            );
            ensure!(
                rule_id == RULE_ID || entry.file_max.is_none(),
                "Rule `{rule_id}` does not support options.thresholds[{index}].fileMax."
            );
            ensure!(
                entry.max != Some(0) && entry.file_max != Some(0),
                "Rule `{rule_id}` requires positive integer limits in options.thresholds[{index}]."
            );
            let label = format!("rule `{rule_id}` options.thresholds[{index}].paths");
            let matcher = GlobMatcher::new(&entry.paths, &label)?;
            thresholds.push(CompiledFolderThreshold {
                matcher,
                max: entry.max,
                file_max: entry.file_max,
            });
        }
        if let Some(ref baseline_file) = options.baseline_file {
            relative_baseline_path(rule_id, "options.baselineFile", baseline_file)?;
        }
        let mut seen_exceptions = BTreeSet::new();
        for entry in &options.exceptions {
            validate_entry(rule_id, entry)?;
            ensure!(
                seen_exceptions.insert((entry.file.as_str(), entry.symbol.as_str())),
                "Rule `{rule_id}` has duplicate entry for `{}` in `{}` under `options.exceptions`.",
                entry.symbol,
                entry.file
            );
        }
        Ok(Self {
            max,
            file_max: options.file_max,
            thresholds,
            baseline_file: options.baseline_file,
            exceptions: options.exceptions,
            count_optional_chaining: options.count_optional_chaining,
            config: ConfigEntries::default(),
        })
    }

    /// Each limit takes its first matching override independently.
    pub fn threshold_for(&self, relative_file: &str) -> u32 {
        self.thresholds
            .iter()
            .find_map(|entry| entry.max.filter(|_| entry.matcher.is_match(relative_file)))
            .unwrap_or(self.max)
    }

    pub fn file_threshold_for(&self, relative_file: &str) -> Option<u32> {
        self.thresholds
            .iter()
            .find_map(|entry| {
                entry
                    .file_max
                    .filter(|_| entry.matcher.is_match(relative_file))
            })
            .or(self.file_max)
    }
}
