//! Thin quality rules registered above `no-mistakes-core`.

use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::any::Any;
use std::path::{Path, PathBuf};

mod csharp;
mod docs;
mod metrics;
mod package_config;
mod path_layout;
mod rust_manifest;
mod swift;
mod ts_graph;
pub use csharp::*;
pub use docs::*;
pub use metrics::*;
pub use package_config::{ExplicitInputs, PackageConfigQualityRules};
pub use path_layout::PathLayoutQualityRules;
pub use rust_manifest::*;
pub use swift::*;
pub use ts_graph::*;

pub type PreparedMarkdownFacts = Box<dyn Any + Send + Sync>;

pub struct MarkdownCandidates<'a> {
    pub child_links: &'a [PathBuf],
    pub link_display_text: &'a [PathBuf],
    pub mermaid_validation: &'a [PathBuf],
    pub reachability: &'a [PathBuf],
    pub structure_budget: &'a [PathBuf],
}

pub type ValidateRuleOptions = fn(&RuleDef) -> Result<()>;
pub type StandaloneQualityRule = fn(&Path, &NoMistakesConfig) -> Result<Vec<RuleFinding>>;
pub type PreparedFilesRule = fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>;
pub type PreparedSourcesRule =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore) -> Result<Vec<RuleFinding>>;
pub type PreparedDeferredRule =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<Vec<RuleFinding>>;
pub type PrepareMarkdownFacts = fn(
    &Path,
    &NoMistakesConfig,
    MarkdownCandidates<'_>,
    &SourceStore,
) -> Result<PreparedMarkdownFacts>;
pub type MarkdownFactsRule =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &(dyn Any + Send + Sync)) -> Result<Vec<RuleFinding>>;
pub type MarkdownFactsSourcesRule = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &(dyn Any + Send + Sync),
    &SourceStore,
) -> Result<Vec<RuleFinding>>;

pub struct QualityRules {
    pub validate_agents_md_max_size: ValidateRuleOptions,
    pub validate_markdown_child_links: ValidateRuleOptions,
    pub validate_markdown_eval_tests: ValidateRuleOptions,
    pub validate_markdown_link_display_text: ValidateRuleOptions,
    pub validate_markdown_reachability: ValidateRuleOptions,
    pub validate_markdown_structure_budget: ValidateRuleOptions,
    pub agents_md_check: StandaloneQualityRule,
    pub agents_md_check_prepared: PreparedDeferredRule,
    pub agents_md_advisories_prepared: PreparedDeferredRule,
    pub markdown_eval_tests_prepared: PreparedSourcesRule,
    pub markdown_link_display_text_prepared: PreparedSourcesRule,
    pub markdown_mermaid_validation_check: PreparedFilesRule,
    pub prepare_markdown_facts: PrepareMarkdownFacts,
    pub run_markdown_child_links: MarkdownFactsRule,
    pub run_markdown_link_display_text: MarkdownFactsRule,
    pub run_markdown_mermaid_validation: MarkdownFactsRule,
    pub run_markdown_reachability: MarkdownFactsSourcesRule,
    pub run_markdown_structure_budget: MarkdownFactsSourcesRule,
    pub csharp: &'static CsharpQualityRules,
    pub docs: &'static DocsQualityRules,
    pub metrics: &'static MetricsQualityRules,
    pub package_config: &'static PackageConfigQualityRules,
    pub path_layout: &'static PathLayoutQualityRules,
    pub rust_manifest: &'static RustManifestQualityRules,
    pub swift: &'static SwiftQualityRules,
    pub ts_graph: &'static TsGraphQualityRules,
}
