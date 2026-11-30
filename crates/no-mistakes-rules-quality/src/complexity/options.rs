use anyhow::{ensure, Result};
use no_mistakes_rule_kernel::baseline::{relative_baseline_path, validate_entry, BaselineEntry};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const RULE_ID: &str = "complexity";
pub const DEFAULT_MAX_COMPLEXITY: u32 = 15;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderThreshold {
    pub paths: Vec<String>,
    pub max: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComplexityRuleOptions {
    #[serde(default)]
    pub max: Option<u32>,
    #[serde(default)]
    pub thresholds: Vec<FolderThreshold>,
    #[serde(default)]
    pub baseline_file: Option<String>,
    #[serde(default)]
    pub exceptions: Vec<BaselineEntry>,
    #[serde(default)]
    pub count_optional_chaining: bool,
}

pub struct CompiledFolderThreshold {
    matcher: GlobMatcher,
    max: u32,
}

pub struct CompiledComplexityOptions {
    pub max: u32,
    pub thresholds: Vec<CompiledFolderThreshold>,
    pub baseline_file: Option<String>,
    pub exceptions: Vec<BaselineEntry>,
    pub count_optional_chaining: bool,
}

impl CompiledComplexityOptions {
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
                entry.max >= 1,
                "Rule `{rule_id}` has invalid value {} for `options.thresholds[{index}].max`. Expected a positive integer.",
                entry.max
            );
            let label = format!("rule `{rule_id}` options.thresholds[{index}].paths");
            let matcher = GlobMatcher::new(&entry.paths, &label)?;
            thresholds.push(CompiledFolderThreshold {
                matcher,
                max: entry.max,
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
            thresholds,
            baseline_file: options.baseline_file,
            exceptions: options.exceptions,
            count_optional_chaining: options.count_optional_chaining,
        })
    }

    /// Returns the first matching folder threshold, or the rule's default `max`.
    pub fn threshold_for(&self, relative_file: &str) -> u32 {
        for entry in &self.thresholds {
            if entry.matcher.is_match(relative_file) {
                return entry.max;
            }
        }
        self.max
    }
}
