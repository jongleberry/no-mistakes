use super::config_diagnostic::ConfigAnchor;
use super::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::unused_allow_policies::UnusedAllowPolicies;
use crate::config::v2::{schema::RuleDef, DisableDirectivePolicy, NoMistakesConfig};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

mod baseline_scope;
pub(crate) use baseline_scope::baseline_profiles;
mod exceptions;
mod finding;
pub(crate) use finding::stale_finding;
mod missing;
mod scope;
pub(crate) use exceptions::ExceptionAudit;
pub(crate) use missing::{
    findings as missing_file_findings,
    findings_with_inferred as missing_file_findings_with_inferred, is_literal_file, MissingFiles,
};
pub(crate) use scope::CheckedScope;

pub(crate) use no_mistakes_rule_kernel::rule_ids::UNUSED_ALLOW_ENTRY as RULE_ID;

pub(crate) struct AllowUsage(Vec<AtomicBool>);

impl AllowUsage {
    pub(crate) fn new(count: usize) -> Self {
        Self((0..count).map(|_| AtomicBool::new(false)).collect())
    }

    pub(crate) fn suppress(&self, matches: impl Iterator<Item = bool>) -> bool {
        let mut suppressed = false;
        for (used, matched) in self.0.iter().zip(matches) {
            if matched {
                used.store(true, Ordering::Relaxed);
                suppressed = true;
            }
        }
        suppressed
    }

    pub(crate) fn unused(&self) -> impl Iterator<Item = usize> + '_ {
        self.0
            .iter()
            .enumerate()
            .filter_map(|(index, used)| (!used.load(Ordering::Relaxed)).then_some(index))
    }
}

pub(crate) struct AllowAudit {
    pub(crate) usage: AllowUsage,
    anchor: ConfigAnchor,
    rule: String,
    option: String,
    missing: Option<MissingFiles>,
    mapping: bool,
    policy: DisableDirectivePolicy,
    policies: UnusedAllowPolicies,
    baseline_profile: Option<String>,
}

impl AllowAudit {
    pub(crate) fn new(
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

    pub(crate) fn new_files(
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

    pub(crate) fn audits_missing_files(&self) -> bool {
        self.missing.is_some()
    }

    pub(crate) fn missing_scope_includes(&self, path: &Path) -> bool {
        self.missing
            .as_ref()
            .is_some_and(|scope| scope.includes_path(path))
    }

    pub(crate) fn finish_files(
        &self,
        eligible: impl Fn(usize) -> bool,
        file: impl Fn(usize) -> String,
        selector: impl Fn(usize) -> String,
    ) -> Vec<RuleFinding> {
        self.finish(
            |index| {
                eligible(index)
                    || self
                        .missing
                        .as_ref()
                        .is_some_and(|scope| scope.contains(&file(index)))
            },
            selector,
        )
    }

    pub(crate) fn finish(
        &self,
        eligible: impl Fn(usize) -> bool,
        selector: impl Fn(usize) -> String,
    ) -> Vec<RuleFinding> {
        if self.policy == DisableDirectivePolicy::Ignore {
            return Vec::new();
        }
        self.usage
            .unused()
            .filter(|index| eligible(*index))
            .map(|index| {
                let selector = selector(index);
                let line = if self.mapping {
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
