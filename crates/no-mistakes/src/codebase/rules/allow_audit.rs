use super::config_diagnostic::ConfigAnchor;
use super::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::unused_allow_policies::UnusedAllowPolicies;
use crate::config::v2::{schema::RuleDef, DisableDirectivePolicy, NoMistakesConfig};
pub(crate) use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod baseline_scope;
pub(crate) use baseline_scope::baseline_profiles;
mod deleted_rows;
#[doc(hidden)]
pub use deleted_rows::DeletedRows;
mod exceptions;
mod exclusions;
pub use exclusions::findings as unused_exclusions;
mod finding;
pub(crate) use finding::stale_finding;
mod missing;
pub(crate) mod queues;
pub use queues::QueueAuditResult;
mod scope;
pub use exceptions::ExceptionAudit;
#[doc(hidden)]
pub use missing::{findings as missing_file_findings, is_literal_file};
pub(crate) use missing::{
    findings_with_inferred as missing_file_findings_with_inferred, MissingFiles,
};
#[doc(hidden)]
pub use scope::CheckedScope;

#[doc(hidden)]
pub use no_mistakes_rule_kernel::rule_ids::UNUSED_ALLOW_ENTRY as RULE_ID;

pub struct AllowAudit {
    pub usage: AllowUsage,
    anchor: ConfigAnchor,
    rule: String,
    option: String,
    missing: Option<MissingFiles>,
    mapping: bool,
    in_baseline: bool,
    policy: DisableDirectivePolicy,
    policies: UnusedAllowPolicies,
    baseline_profile: Option<String>,
}

impl AllowAudit {
    pub fn new(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        sources: Option<&SourceStore>,
        option: &str,
        count: usize,
    ) -> Self {
        let policy = config.effective_unused_allow_policy(rule);
        let anchor = if count == 0 || policy == DisableDirectivePolicy::Ignore {
            ConfigAnchor::fallback()
        } else {
            ConfigAnchor::resolve(root, config, sources, rule)
        };
        let baseline_profile = (config.baseline_ratchet.is_some()
            && policy == DisableDirectivePolicy::Advise)
            .then(|| baseline_scope::profile(anchor.file(), rule));
        Self {
            usage: AllowUsage::new(count),
            missing: None,
            in_baseline: false,
            mapping: rule
                .options
                .get(option)
                .is_some_and(serde_yaml::Value::is_mapping),
            anchor,
            baseline_profile,
            rule: rule.rule.clone(),
            option: option.to_string(),
            policy,
            policies: config.unused_allow_policies.clone(),
        }
    }

    pub fn new_files(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        sources: Option<&SourceStore>,
        option: &str,
        count: usize,
    ) -> Self {
        Self::new_files_with_inferred(root, config, rule, sources, option, count, None)
    }

    pub(crate) fn new_files_with_inferred(
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        sources: Option<&SourceStore>,
        option: &str,
        count: usize,
        inferred: Option<&crate::codebase::config::InferredRoots>,
    ) -> Self {
        let mut audit = Self::new(root, config, rule, sources, option, count);
        if count > 0 && audit.policy != DisableDirectivePolicy::Ignore {
            audit.missing = match inferred {
                Some(inferred) => {
                    MissingFiles::new_with_inferred(root, config, rule, sources, inferred)
                }
                None => MissingFiles::new(root, config, rule, sources),
            };
        }
        audit
    }

    /// Report the entries where they are written: in a committed baseline file.
    pub(crate) fn in_baseline(mut self, root: &Path, file: &str, sources: &SourceStore) -> Self {
        self.anchor = ConfigAnchor::baseline(root, file, sources);
        self.in_baseline = true;
        self
    }

    pub fn reports_unused(&self) -> bool {
        self.policy != DisableDirectivePolicy::Ignore
    }

    pub(crate) fn audits_missing_files(&self) -> bool {
        self.missing.is_some()
    }

    pub(crate) fn missing_scope_includes(&self, path: &Path) -> bool {
        self.missing
            .as_ref()
            .is_some_and(|scope| scope.includes_path(path))
    }

    pub(crate) fn is_missing(&self, file: &str) -> bool {
        self.missing
            .as_ref()
            .is_some_and(|scope| scope.contains(file))
    }

    /// `file` is a path and never a glob.
    pub(crate) fn is_deleted(
        &self,
        file: &str,
        git_index: impl FnOnce() -> Arc<Vec<PathBuf>>,
    ) -> bool {
        self.missing
            .as_ref()
            .is_some_and(|scope| scope.is_deleted(file, git_index))
    }

    #[doc(hidden)]
    pub fn finish_files(
        &self,
        eligible: impl Fn(usize) -> bool,
        file: impl Fn(usize) -> String,
        selector: impl Fn(usize) -> String,
    ) -> Vec<RuleFinding> {
        self.finish(
            |index| eligible(index) || self.is_missing(&file(index)),
            selector,
        )
    }

    pub fn finish(
        &self,
        eligible: impl Fn(usize) -> bool,
        selector: impl Fn(usize) -> String,
    ) -> Vec<RuleFinding> {
        if !self.reports_unused() {
            return Vec::new();
        }
        self.usage
            .unused()
            .filter(|index| eligible(*index))
            .map(|index| {
                let selector = selector(index);
                let line = if self.in_baseline {
                    self.anchor.row_line("entries", index)
                } else if self.mapping {
                    self.anchor.option_key_line(&self.option, &selector)
                } else {
                    self.anchor.option_item_line(&self.option, index)
                };
                let finding = stale_finding(
                    &self.anchor,
                    (&self.policies, self.policy),
                    &self.rule,
                    &self.option,
                    selector,
                    line,
                );
                if let Some(profile) = &self.baseline_profile {
                    self.policies.record_profile(&finding, profile);
                }
                finding
            })
            .collect()
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
