use super::RULE_ID;
use crate::complexity::{CompiledComplexityOptions, ComplexityRuleOptions, FolderThreshold};
use anyhow::{ensure, Result};
use no_mistakes_rule_kernel::baseline::{
    relative_baseline_slash_path, BaselineEntry, BaselineIndex,
};
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
pub enum CrapScope {
    #[default]
    #[serde(deserialize_with = "no_mistakes_rule_kernel::validate_options::deserialize_no_fields")]
    Project,
    File {
        paths: Vec<String>,
    },
    Diff {
        base: String,
    },
}

/// How a function with no usable LCOV line coverage is scored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UnknownCoverage {
    #[default]
    Unanalyzable,
    /// Score the function as fully covered, so its CRAP score is its complexity.
    Complexity,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CrapRuleOptions {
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
    #[serde(default)]
    pub include_generated: bool,
    #[serde(default)]
    pub lcov_files: Vec<String>,
    #[serde(default)]
    pub lcov_providers: no_mistakes_rule_kernel::lcov_providers::LcovProviders,
    #[serde(default)]
    pub scope: CrapScope,
    #[serde(default)]
    pub unknown_coverage: UnknownCoverage,
}

pub struct CompiledCrapOptions {
    pub limits: CompiledComplexityOptions,
    pub lcov_files: Vec<String>,
    pub lcov_providers: no_mistakes_rule_kernel::lcov_providers::LcovProviders,
    pub scope: CrapScope,
    pub unknown_coverage: UnknownCoverage,
    /// Filled from the baseline file's `maxComplexity` entries by the caller.
    pub complexity_ceilings: BaselineIndex,
}

impl CompiledCrapOptions {
    pub fn compile(raw: CrapRuleOptions) -> Result<Self> {
        let scope = match raw.scope {
            CrapScope::File { paths } => CrapScope::File {
                paths: paths
                    .iter()
                    .map(|p| relative_baseline_slash_path(RULE_ID, "options.scope.paths", p))
                    .collect::<Result<_>>()?,
            },
            CrapScope::Diff { base } => {
                ensure!(!base.trim().is_empty(), "Rule `crap` requires a diff base");
                CrapScope::Diff { base }
            }
            CrapScope::Project => CrapScope::Project,
        };
        let limits = CompiledComplexityOptions::compile_for(
            ComplexityRuleOptions {
                include_generated: raw.include_generated,
                max: raw.max,
                file_max: None,
                thresholds: raw.thresholds,
                baseline_file: raw.baseline_file,
                exceptions: raw.exceptions,
                count_optional_chaining: raw.count_optional_chaining,
            },
            RULE_ID,
            30,
        )?;
        let mut lcov_files = raw
            .lcov_files
            .iter()
            .map(|p| relative_baseline_slash_path(RULE_ID, "options.lcovFiles", p))
            .collect::<Result<Vec<_>>>()?;
        lcov_files.sort();
        lcov_files.dedup();
        Ok(Self {
            limits,
            lcov_files,
            lcov_providers: raw.lcov_providers,
            scope,
            unknown_coverage: raw.unknown_coverage,
            complexity_ceilings: BaselineIndex::default(),
        })
    }
}
