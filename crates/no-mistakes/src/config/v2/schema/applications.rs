use super::{
    rule_targets, DisableDirectivePolicy, NoMistakesConfig, QueueFactoryRoles, RuleDef, RuleScope,
};
use anyhow::Result;

impl NoMistakesConfig {
    pub fn queue_factory_roles(&self) -> QueueFactoryRoles {
        self.queues
            .factories
            .clone()
            .with_project_wait_scopes_from(self.projects.values().map(|project| {
                (
                    project.root.as_deref(),
                    project.queues.wait_scopes.as_slice(),
                )
            }))
    }

    pub fn rule_applications<'a>(&'a self, rule_id: &str) -> Vec<&'a RuleDef> {
        self.rules
            .iter()
            .filter(move |rule| {
                rule.enabled && rule.rule == rule_id && self.rule_has_effective_target(rule)
            })
            .collect()
    }

    /// True when every enabled application of `rule_id` is `severity: advisory`.
    /// Any `error` application keeps the rule failing, so recall never drops.
    pub fn rule_is_advisory(&self, rule_id: &str) -> bool {
        let applications = self.rule_applications(rule_id);
        !applications.is_empty()
            && applications
                .iter()
                .all(|rule| rule.severity == super::RuleSeverity::Advisory)
    }

    pub fn rule_configured(&self, rule_id: &str) -> bool {
        !self.rule_applications(rule_id).is_empty()
    }

    pub fn rule_application_options<T: for<'de> serde::Deserialize<'de> + Default>(
        &self,
        rule_id: &str,
    ) -> Vec<T> {
        self.rule_applications(rule_id)
            .into_iter()
            .map(RuleDef::rule_options)
            .collect()
    }

    /// Fallible counterpart for check entrypoints that must reject malformed
    /// configured rule options instead of using the legacy default fallback.
    pub fn try_rule_application_options<T: for<'de> serde::Deserialize<'de> + Default>(
        &self,
        rule_id: &str,
    ) -> Result<Vec<T>> {
        self.rule_applications(rule_id)
            .into_iter()
            .map(RuleDef::try_rule_options)
            .collect()
    }

    /// Suppression hygiene is bounded to explicitly declared rule applications.
    pub fn audits_disable_directives(&self) -> bool {
        self.report_unused_disable_directives != DisableDirectivePolicy::Ignore
            && !self.rules.is_empty()
    }

    pub fn effective_unused_allow_policy(&self, rule: &RuleDef) -> DisableDirectivePolicy {
        rule.report_unused_allow_entries
            .unwrap_or_else(|| self.legacy_aware_unused_allow_default(Some(rule.rule.as_str())))
    }

    /// An explicit repository policy applies to every rule. When it is unset,
    /// the default is per rule: rules that already failed on stale allowances
    /// before the shared audit keep `Report`, newly audited rules keep `Advise`.
    fn legacy_aware_unused_allow_default(&self, rule: Option<&str>) -> DisableDirectivePolicy {
        self.report_unused_allow_entries.unwrap_or_else(|| {
            rule.map_or(
                DisableDirectivePolicy::Advise,
                DisableDirectivePolicy::default_unused_allow_entries_for,
            )
        })
    }

    pub fn audits_unused_allow_entries_for(&self, rule_ids: &[&str]) -> bool {
        rule_ids.iter().any(|id| {
            self.rule_applications(id).into_iter().any(|rule| {
                self.effective_unused_allow_policy(rule) != DisableDirectivePolicy::Ignore
            })
        })
    }

    pub fn unused_allow_policy_for(
        &self,
        finding: &no_mistakes_rule_kernel::finding::RuleFinding,
    ) -> DisableDirectivePolicy {
        self.unused_allow_policies
            .policy_for(finding)
            .unwrap_or_else(|| self.legacy_aware_unused_allow_default(finding.import.as_deref()))
    }

    pub(crate) fn rule_has_effective_target(&self, rule: &RuleDef) -> bool {
        rule.scope == Some(RuleScope::Repository)
            || rule
                .projects
                .iter()
                .any(|project| self.projects.contains_key(project))
            || rule_targets::rule_has_effective_test_target(rule)
            || rule_targets::rule_has_playwright_apps_target(rule, self)
    }
}
