use super::{
    rule_targets, DisableDirectivePolicy, NoMistakesConfig, QueueFactoryRoles, RuleDef, RuleScope,
};
use crate::source_locations::ConfigPath;
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::ApplicationOrigin;
use std::path::PathBuf;

impl NoMistakesConfig {
    pub fn queue_factory_roles(&self) -> QueueFactoryRoles {
        let mut roles = self.queues.factories.clone();
        roles.single_flight.clone_from(&self.queues.single_flight);
        roles.with_project_wait_scopes_from(self.projects.values().map(|project| {
            (
                project.root.as_deref(),
                project.queues.wait_scopes.as_slice(),
            )
        }))
    }

    /// Producer and worker globs opt into every queue finding. Without them, also
    /// with empty lists, only the top-level policies that were switched on are
    /// reported.
    #[doc(hidden)]
    pub fn queue_topology_configured(&self) -> bool {
        self.projects.values().any(|project| {
            !project.queues.enqueue_globs().is_empty() || !project.queues.worker_globs().is_empty()
        })
    }

    pub fn rule_applications<'a>(&'a self, rule_id: &str) -> Vec<&'a RuleDef> {
        self.rule_application_entries(rule_id)
            .into_iter()
            .map(|(_, rule)| rule)
            .collect()
    }

    /// Every enabled row of `rule_id` with the file it was declared in, its position
    /// among the enabled rows of the rule in that file, and whether it has an
    /// effective target. Untargeted rows stay in the list so they hold their
    /// position and claim their base match, as at another revision.
    pub fn rule_application_origins(&self, rule_id: &str) -> Vec<ApplicationOrigin> {
        let mut seen: std::collections::HashMap<PathBuf, usize> = std::collections::HashMap::new();
        let mut origins = Vec::new();
        for (index, rule) in self.rules.iter().enumerate() {
            if !(rule.enabled && rule.rule == rule_id) {
                continue;
            }
            let key = ConfigPath::default().key("rules").index(index);
            let file = match self.config_provenance.origin(&key) {
                Some((file, _)) => file.to_path_buf(),
                None => self.loaded_config_path.0.clone().unwrap_or_default(),
            };
            let count = seen.entry(file.clone()).or_insert(0);
            let ordinal = *count;
            *count += 1;
            origins.push(ApplicationOrigin {
                file,
                ordinal,
                name: rule.name.clone(),
                targeted: self.rule_has_effective_target(rule),
            });
        }
        origins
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
            .unwrap_or(self.report_unused_allow_entries)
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
            .unwrap_or(self.report_unused_allow_entries)
    }

    #[doc(hidden)]
    pub fn apply_playwright_apps_target(&self, rule: &mut RuleDef) {
        if rule_targets::rule_has_playwright_apps_target(rule, self) {
            rule.tests.playwright = self.tests.playwright.apps.keys().cloned().collect();
        }
    }

    #[doc(hidden)]
    pub fn rule_has_effective_target(&self, rule: &RuleDef) -> bool {
        rule.scope == Some(RuleScope::Repository)
            || rule
                .projects
                .iter()
                .any(|project| self.projects.contains_key(project))
            || rule_targets::rule_has_effective_test_target(rule)
            || rule_targets::rule_has_playwright_apps_target(rule, self)
    }
}
