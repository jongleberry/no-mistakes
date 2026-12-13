use super::{BaselineEntry, BaselineSite};
use crate::{
    codebase::{
        check_facts::CheckFactPlan,
        dependencies::extract::is_indexable,
        postgres_analysis::{
            identifier_plan::SqlIdentifierScan, options::EmbeddedSqlOptions,
            scans::EmbeddedSqlRuleScan,
        },
        rules::{path_filter::RulePathFilter, test_no_duplicate_bodies},
    },
    config::v2::NoMistakesConfig,
};
use anyhow::Result;
use no_mistakes_rule_kernel::check_ratchet::Coverage;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
#[doc(hidden)]
pub enum BaselineCoverage {
    Incomplete,
    Complete {
        native_sql: bool,
        scopes: Box<SqlScopes>,
    },
}

pub struct SqlScopes {
    root: PathBuf,
    max: BTreeMap<String, (EmbeddedSqlOptions, Vec<EmbeddedSqlRuleScan>)>,
    low: BTreeMap<String, Vec<SqlIdentifierScan>>,
    native: std::sync::Arc<Vec<crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope>>,
    rules: BTreeMap<String, Vec<RulePathFilter>>,
    native_scopes_planned: bool,
    catalogs: BTreeMap<String, BTreeSet<PathBuf>>,
    observed_advisories: advisory_scope::ObservedAdvisories,
    external_tests: ProjectPaths,
    no_empty: advisory_scope::NoEmptyScope,
    runner_policy: runner_scope::RunnerPolicyScope,
    allow_audits: BTreeSet<String>,
    recovered_ownerless: BTreeMap<String, BTreeSet<PathBuf>>,
}
use test_no_duplicate_bodies::project_paths::ProjectPaths;
mod advisory_scope;
mod legacy_helpers;
mod profile;
mod runner_scope;
mod sql_scopes;
pub(crate) use profile::{annotation_head_profile_id, profile_id};
impl BaselineCoverage {
    pub fn planned(root: &Path, config: &NoMistakesConfig, plan: &CheckFactPlan) -> Result<Self> {
        let mut rules: BTreeMap<String, Vec<RulePathFilter>> = BTreeMap::new();
        for rule in config.rules.iter().filter(|rule| rule.enabled) {
            rules
                .entry(rule.rule.clone())
                .or_default()
                .push(RulePathFilter::new(root, config, rule)?);
        }
        Ok(Self::Complete {
            native_sql: plan.postgres_schema || plan.postgres_dml,
            scopes: Box::new(SqlScopes {
                root: root.to_path_buf(),
                max: profile::embedded_sql_scopes(plan),
                low: plan
                    .sql_identifier_profiles
                    .iter()
                    .map(|(profile, scans)| (profile_id(profile, true), scans.clone()))
                    .collect(),
                native: std::sync::Arc::clone(&plan.postgres_native_ratchet_scopes),
                native_scopes_planned: plan.baseline_ratchet,
                rules,
                catalogs: advisory_scope::catalogs(root, config, plan)?,
                observed_advisories: Default::default(),
                external_tests: ProjectPaths::new(root, config),
                no_empty: advisory_scope::NoEmptyScope::new(root, config)?,
                runner_policy: runner_scope::RunnerPolicyScope::new(root, config)?,
                allow_audits: crate::codebase::rules::allow_audit::baseline_profiles(root, config),
                recovered_ownerless: BTreeMap::new(),
            }),
        })
    }

    pub fn set_runner_directory_covered(&mut self, covered: bool) {
        if let Self::Complete { scopes, .. } = self {
            scopes.runner_policy.set_directory_covered(covered);
        }
    }
    #[doc(hidden)]
    pub fn set_incomplete_unused_directive_paths(&mut self, paths: BTreeSet<PathBuf>) {
        if let Self::Complete { scopes, .. } = self {
            // Stored fingerprints cannot identify the target rule of an unmatched directive.
            scopes.observed_advisories.incomplete_unused_directives = paths;
        }
    }

    pub(super) fn checked(&self, entry: &BaselineEntry) -> bool {
        let Self::Complete { native_sql, scopes } = self else {
            return false;
        };
        let Some(path) = scopes
            .external_tests
            .resolve(&scopes.root, &entry.kind, &entry.file)
        else {
            return false;
        };
        if !entry.analysis_profiles.is_empty() {
            return entry
                .analysis_profiles
                .iter()
                .all(|profile| scopes.profile_covers(&entry.kind, profile, &path, &entry.file));
        }
        let kind = entry.kind.as_str();
        let advisory = kind.strip_prefix("advisory:");
        if advisory.is_some_and(|rule| {
            scopes
                .catalogs
                .get(rule)
                .is_some_and(|catalogs| catalogs.contains(&path))
        }) {
            return true;
        }
        let postgres_advisory = kind.starts_with("advisory:postgres-");
        if matches!(kind, "unanalyzable" | "unproven-query") || postgres_advisory {
            let native = kind != "unproven-query"
                && *native_sql
                && scopes.native_covers(advisory, &path, &entry.file, false);
            native
                || scopes.embedded_covers(advisory, &path, &entry.file)
                || advisory.is_some_and(|rule| scopes.recovered_ownerless_covers(rule, &path))
        } else if let Some(rule) = advisory {
            scopes.rule_covers(rule, &path)
        } else {
            true
        }
    }
}

impl Coverage for BaselineCoverage {
    fn is_complete(&self) -> bool {
        matches!(self, Self::Complete { .. })
    }

    fn retain_unchecked_profiles(&self, site: &BaselineSite, profiles: &mut BTreeSet<String>) {
        if let Self::Complete { scopes, .. } = self {
            let path = scopes.root.join(&site.file);
            profiles
                .retain(|profile| !scopes.profile_covers(&site.kind, profile, &path, &site.file));
        }
    }

    fn retain_unchecked_entry(&self, entry: &mut BaselineEntry) -> bool {
        if self.checked(entry) {
            return false;
        }
        if let Self::Complete { scopes, .. } = self {
            let path = scopes.root.join(&entry.file);
            entry
                .analysis_profiles
                .retain(|profile| !scopes.profile_covers(&entry.kind, profile, &path, &entry.file));
        }
        true
    }

    fn can_transfer_owner_profile(
        &self,
        site: &BaselineSite,
        entry_profiles: &BTreeSet<String>,
    ) -> bool {
        let Self::Complete { scopes, .. } = self else {
            return false;
        };
        let Some(prefix) = single_owner_prefix(&site.analysis_profiles) else {
            return false;
        };
        if entry_profiles.is_empty()
            || !entry_profiles
                .iter()
                .all(|profile| profile.starts_with(prefix))
        {
            return false;
        }
        let path = scopes.root.join(&site.file);
        entry_profiles
            .iter()
            .all(|profile| scopes.profile_covers(&site.kind, profile, &path, &site.file))
    }
}

fn single_owner_prefix(profiles: &BTreeSet<String>) -> Option<&'static str> {
    if profiles.len() != 1 {
        return None;
    }
    let profile = profiles.iter().next()?;
    [
        super::SQL_ADVISORY_OWNER_PROFILE,
        super::REQUIRED_PREDICATE_OWNER_PROFILE,
    ]
    .into_iter()
    .find(|prefix| profile.starts_with(prefix))
}
