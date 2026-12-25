use crate::yaml_document::{Document, SingleDocumentError};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::{EffectiveRuleAnalysis, Unanalyzable};
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::RulePathFilter;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rule_kernel::suppression::{
    retain_unsuppressed_with_index, suppress_domain_findings_with_sources, SuppressedFinding,
    SuppressionIndex, SuppressionSources, SuppressionTarget,
};
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Where one rule application is declared: its config file and its position
/// among the enabled applications of that rule in the file.
#[derive(Clone, Debug)]
pub struct ApplicationOrigin {
    pub file: PathBuf,
    pub ordinal: usize,
    pub name: Option<String>,
    /// False for an enabled row with no effective target: it is not in
    /// `rule_applications`, but it still holds a position and a base match.
    pub targeted: bool,
}

#[derive(Clone, Debug)]
pub struct YamlParseError {
    pub line: usize,
    pub message: String,
}

pub struct PositionalYaml {
    pub document: Document,
    pub incomplete_line: Option<usize>,
    pub recovery: Option<Document>,
}

impl fmt::Display for YamlParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Default)]
pub struct FileSelection<'a> {
    pub use_sources: bool,
    pub predicate: Option<&'a (dyn Fn(&Path) -> bool + Sync)>,
}

impl<'a> FileSelection<'a> {
    pub fn with_sources() -> Self {
        Self {
            use_sources: true,
            predicate: None,
        }
    }

    pub fn matching(mut self, predicate: &'a (dyn Fn(&Path) -> bool + Sync)) -> Self {
        self.predicate = Some(predicate);
        self
    }
}

pub struct SelectedRuleFiles {
    pub files: Vec<PathBuf>,
    pub roots: Vec<PathBuf>,
}

pub trait ActionsRuleHost: RuleSources + SuppressionSources + Sync {
    fn root(&self) -> &Path;
    fn resolve_path(&self, path: &Path) -> PathBuf;
    fn rule_applications(&self, rule_id: &str) -> Vec<&RuleDef>;
    fn allow_item_line(&self, rule: &RuleDef, index: usize) -> usize;
    fn config_entries(&self, rule: &RuleDef) -> ConfigEntries;
    fn effective_rule_analysis(&self, rule: &RuleDef) -> Result<EffectiveRuleAnalysis>;
    fn unanalyzable_override(&self) -> Option<Unanalyzable>;
    fn rule_path_filter(&self, rule: &RuleDef) -> Result<RulePathFilter>;
    fn select_rule_files(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
        options: FileSelection<'_>,
    ) -> Result<SelectedRuleFiles>;
    fn target_roots(&self, rule: &RuleDef) -> Vec<PathBuf>;
    fn allowed_by_roots_and_skip(&self, path: &Path, roots: &[PathBuf]) -> bool;
    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, YamlParseError>;
    fn parse_yaml_documents_path(&self, path: &Path) -> Result<(), String>;
    fn positional_yaml(&self, path: &Path, source: &str) -> Arc<PositionalYaml>;
    fn parse_loaded_yaml(
        &self,
        path: &Path,
        source: &str,
        trim_bom: bool,
    ) -> Result<Arc<serde_yaml::Value>, YamlParseError>;
    fn parse_loaded_positional_yaml(
        &self,
        path: &Path,
        source: &str,
    ) -> Result<Arc<Document>, SingleDocumentError>;
    fn is_workflow_path(&self, path: &Path) -> bool;
    fn workflow_in_root(&self, path: &Path) -> Result<bool, Arc<std::io::Error>>;
    fn guard_workflows(&self, paths: Vec<PathBuf>);
    fn workflow_is_guarded(&self, path: &Path) -> bool;
    fn classify_suppression(
        &self,
        finding: &RuleFinding,
        advisory: bool,
    ) -> Option<SuppressedFinding>
    where
        Self: Sized,
    {
        let mut candidate = vec![finding];
        let mut suppressed =
            suppress_domain_findings_with_sources(self.root(), &mut candidate, self, |item| {
                SuppressionTarget {
                    domain: "filesystem",
                    rule: &item.rule,
                    file: &item.file,
                    line: Some(item.line),
                    reason: &item.message,
                    identity: None,
                }
            });
        suppressed.pop().map(|mut record| {
            record.native_advisory = advisory;
            record
        })
    }
    fn missing_allow_audit_scope_incomplete(&self) -> bool;
    fn missing_file_findings(
        &self,
        rule: &RuleDef,
        option: &str,
        entries: &[(String, String)],
    ) -> Vec<RuleFinding>;
    fn suppression_index_for_path(&self, path: &Path) -> Option<Self::Index>;
    fn suppress_for_path(&self, path: &Path, findings: &mut Vec<RuleFinding>) {
        if findings.is_empty() {
            return;
        }
        if let Some(index) = self.suppression_index_for_path(path) {
            retain_unsuppressed_with_index(findings, &index);
        }
    }
    fn suppress_with_source(&self, findings: &mut Vec<RuleFinding>, source: &str);
    fn has_disable_file_comment(&self, source: &str, rule_id: &str) -> bool;
    fn file_disabled(&self, path: &Path, rule_id: &str) -> bool {
        self.suppression_index_for_path(path)
            .is_some_and(|index| index.matching(rule_id, None, true).is_some())
    }
    fn skip_empty_allow_audit(&self, rule: &RuleDef, allow_empty: bool) -> bool;
    fn validated_regular_path(&self, candidate: &Path) -> Option<PathBuf>;
    fn git_index_paths_for(&self, roots: &[PathBuf]) -> Vec<Arc<Vec<PathBuf>>>;
    fn tracked_analysis_paths_for(&self, roots: &[PathBuf]) -> Vec<Arc<Vec<PathBuf>>> {
        self.git_index_paths_for(roots)
    }
    fn collect_config_errors(
        &self,
        config_path: Option<&Path>,
        rule_id: &str,
        collect: &(dyn Fn(&RuleDef) -> Result<BTreeSet<String>> + Sync),
        errors: &mut Vec<String>,
    );
    fn trace<T>(&self, _name: &str, f: impl FnOnce() -> T) -> T {
        f()
    }
    fn is_valid_branch_name(&self, ref_name: &str) -> bool;
    /// Merge-base ref from `check --base`. Absent unless the caller opted in.
    fn allow_shrink_base(&self) -> Option<&str>;
    /// Config file this run loaded, when there is a root config file.
    fn loaded_config_path(&self) -> Option<&Path>;
    /// The config file `check --config` selected. Only that file loads, so only that
    /// file is compared at the merge base; `None` means automatic discovery.
    fn explicit_config_path(&self) -> Option<&Path> {
        None
    }
    /// Declaring file, position and name of every enabled row of the rule, in
    /// config order, including rows without a target. The targeted ones appear in
    /// the same order as `rule_applications`. Fragments are their own files.
    fn rule_application_origins(&self, rule_id: &str) -> Vec<ApplicationOrigin> {
        let file = self
            .loaded_config_path()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        self.rule_applications(rule_id)
            .into_iter()
            .enumerate()
            .map(|(ordinal, rule)| ApplicationOrigin {
                file: file.clone(),
                ordinal,
                name: rule.name.clone(),
                targeted: true,
            })
            .collect()
    }
}
